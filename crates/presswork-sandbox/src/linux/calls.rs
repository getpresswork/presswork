use std::collections::BTreeMap;

use libc::c_long;
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch, apply_filter,
};

use crate::SandboxError;

/// These calls of new kernels are not in `libc` for each processor. Their numbers are
/// the same on all of them.
const FCHMODAT2: c_long = 452;
const SETXATTRAT: c_long = 463;
const REMOVEXATTRAT: c_long = 466;
const FILE_SETATTR: c_long = 469;
/// On x86, a program can also use the numbers of the x32 interface.
const X32: c_long = 0x4000_0000;
const FS_IOC_SETFLAGS: u64 = 0x4008_6602;
const FS_IOC_FSSETXATTR: u64 = 0x401c_5820;

/// The network, other processes, their shared memory, the keys of the person, and new
/// namespaces. Without a new session or group, one signal can stop all programs.
const CLOSED: [c_long; 31] = [
    libc::SYS_socket,
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
    libc::SYS_pidfd_getfd,
    libc::SYS_kcmp,
    libc::SYS_shmget,
    libc::SYS_shmat,
    libc::SYS_msgget,
    libc::SYS_msgrcv,
    libc::SYS_msgsnd,
    libc::SYS_mq_open,
    libc::SYS_add_key,
    libc::SYS_request_key,
    libc::SYS_keyctl,
    libc::SYS_bpf,
    libc::SYS_perf_event_open,
    libc::SYS_userfaultfd,
    libc::SYS_unshare,
    libc::SYS_setns,
    libc::SYS_mount,
    libc::SYS_umount2,
    libc::SYS_pivot_root,
    libc::SYS_chroot,
    libc::SYS_open_tree,
    libc::SYS_move_mount,
    libc::SYS_fsopen,
    libc::SYS_setsid,
    libc::SYS_setpgid,
    libc::SYS_truncate,
    FILE_SETATTR,
];

/// A program can do its work without these calls, because it then uses an older one
/// that the filter can read.
const UNKNOWN: [c_long; 5] = [
    libc::SYS_clone3,
    libc::SYS_openat2,
    libc::SYS_io_uring_setup,
    libc::SYS_io_uring_enter,
    libc::SYS_io_uring_register,
];

/// Landlock does not know the calls that change the mode, the owner, or the time of a
/// file. They seem to work, so that a program can still copy a file, but they do
/// nothing.
const WITHOUT_EFFECT: [c_long; 13] = [
    libc::SYS_fchmod,
    libc::SYS_fchmodat,
    FCHMODAT2,
    libc::SYS_fchown,
    libc::SYS_fchownat,
    libc::SYS_utimensat,
    libc::SYS_setxattr,
    libc::SYS_lsetxattr,
    libc::SYS_fsetxattr,
    SETXATTRAT,
    libc::SYS_removexattr,
    libc::SYS_lremovexattr,
    REMOVEXATTRAT,
];

#[cfg(target_arch = "x86_64")]
const OLD_WITHOUT_EFFECT: [c_long; 6] = [
    libc::SYS_chmod,
    libc::SYS_chown,
    libc::SYS_lchown,
    libc::SYS_utime,
    libc::SYS_utimes,
    libc::SYS_futimesat,
];
#[cfg(not(target_arch = "x86_64"))]
const OLD_WITHOUT_EFFECT: [c_long; 0] = [];

#[cfg(target_arch = "x86_64")]
const OLD_OPEN: [c_long; 1] = [libc::SYS_open];
#[cfg(not(target_arch = "x86_64"))]
const OLD_OPEN: [c_long; 0] = [];

type Rules = BTreeMap<c_long, Vec<SeccompRule>>;

/// Closes the calls for this process, and for each program that it starts.
pub(super) fn close() -> Result<(), SandboxError> {
    let closed = always(CLOSED).chain(some_uses()?).collect();
    let without_effect = always(WITHOUT_EFFECT).chain(always(OLD_WITHOUT_EFFECT));
    let filters = [
        (closed, error(libc::EPERM)),
        (always(UNKNOWN).collect(), error(libc::ENOSYS)),
        (without_effect.collect(), error(0)),
    ];
    for (rules, action) in filters {
        apply_filter(&program(rules, action)?).map_err(SandboxError::failed)?;
    }
    Ok(())
}

fn error(number: i32) -> SeccompAction {
    SeccompAction::Errno(number.unsigned_abs())
}

fn always<const N: usize>(calls: [c_long; N]) -> impl Iterator<Item = (c_long, Vec<SeccompRule>)> {
    calls.into_iter().map(|call| (call, Vec::new()))
}

/// Calls that are closed only with some arguments.
fn some_uses() -> Result<Rules, SandboxError> {
    let namespaces = [
        libc::CLONE_NEWUSER,
        libc::CLONE_NEWNS,
        libc::CLONE_NEWPID,
        libc::CLONE_NEWNET,
        libc::CLONE_NEWIPC,
        libc::CLONE_NEWUTS,
        libc::CLONE_NEWCGROUP,
    ]
    .map(|flag| has_bits(0, flag, flag));
    // A terminal can get words that the person did not type.
    let requests = [
        libc::TIOCSTI,
        libc::TIOCLINUX,
        FS_IOC_SETFLAGS,
        FS_IOC_FSSETXATTR,
    ]
    .map(|request| rule(1, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, request));
    // An old kernel permits a program to empty a file that it opens only to read.
    let empties = |argument| has_bits(argument, libc::O_ACCMODE | libc::O_TRUNC, libc::O_TRUNC);
    // The program can change its own limits, but not the ones of other programs.
    let others = rule(0, SeccompCmpArgLen::Dword, SeccompCmpOp::Ne, 0);
    let mut rules: Rules = BTreeMap::from([
        (
            libc::SYS_clone,
            namespaces.into_iter().collect::<Result<_, _>>()?,
        ),
        (
            libc::SYS_ioctl,
            requests.into_iter().collect::<Result<_, _>>()?,
        ),
        (libc::SYS_openat, vec![empties(2)?]),
        (libc::SYS_prlimit64, vec![others?]),
    ]);
    for call in OLD_OPEN {
        rules.insert(call, vec![empties(1)?]);
    }
    Ok(rules)
}

fn has_bits(argument: u8, mask: i32, bits: i32) -> Result<SeccompRule, SandboxError> {
    let bits = u64::from(bits.cast_unsigned());
    let mask = u64::from(mask.cast_unsigned());
    rule(
        argument,
        SeccompCmpArgLen::Dword,
        SeccompCmpOp::MaskedEq(mask),
        bits,
    )
}

fn rule(
    argument: u8,
    length: SeccompCmpArgLen,
    compare: SeccompCmpOp,
    value: u64,
) -> Result<SeccompRule, SandboxError> {
    SeccompCondition::new(argument, length, compare, value)
        .and_then(|condition| SeccompRule::new(vec![condition]))
        .map_err(SandboxError::failed)
}

fn program(mut rules: Rules, action: SeccompAction) -> Result<BpfProgram, SandboxError> {
    if cfg!(target_arch = "x86_64") {
        let x32: Rules = rules
            .iter()
            .map(|(call, rules)| (call | X32, rules.clone()))
            .collect();
        rules.extend(x32);
    }
    let processor = TargetArch::try_from(std::env::consts::ARCH).map_err(SandboxError::failed)?;
    SeccompFilter::new(rules, SeccompAction::Allow, action, processor)
        .and_then(BpfProgram::try_from)
        .map_err(SandboxError::failed)
}
