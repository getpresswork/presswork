# Operations

This chapter describes how administrators operate a Presswork server.

## Admin console

The admin console is a part of the web portal for administrators. It shows:

- Users, organizations, teams, and roles.
- The storage use and the quota of each organization.
- The audit log, with filters.
- The job queues: optical character recognition (OCR), exports, routines, AI batch jobs, and summary emails.
- The health of the database, the blob store, the search index, and the workers of the server.
- The AI policy and the AI cost reports.

In milestone 3, the desktop application has **Administration…** for administrators (D239). It has an overview with the counts and the library storage of the organization, and the members and their roles. It also has the invites (D234), the house style of the organization (D318), and the audit log of these changes (D237).

Server administrators (D240) also see the group **Server**. It shows the version, the counts, the jobs, and the backups of the server. It also lists all organizations (and makes a new one), all users (the server role and reset tokens), and the failed jobs. Teams, quotas, and the AI pages come later.

## Backups and restore

In milestone 3, the commands `presswork-server backup` and `presswork-server restore` write and read one backup file with the database and the library files (D233). With `backup_folder`, the server makes a backup each day, checks it, and keeps the last files (D238). `presswork-server check-backup` checks one file. Refer to [Server](server.md). The plan:

- The server makes scheduled backups of the database and the blobs.
- Point-in-time recovery uses the write-ahead log of PostgreSQL.
- A restore test runs on a schedule. It restores the last backup into a temporary database and checks it.
- The backups of encrypted projects stay encrypted.

## Enterprise deployment

- The desktop application uses the proxy settings and the certificate authorities of the operating system.
- Administrators can set managed settings for all desktops of the organization, for example the server address, the update check, and the AI policy. Windows uses Group Policy, macOS uses configuration profiles, and Linux uses a system settings file.
- The installers support silent installation.

## Data retention

Each organization can set retention rules for chat messages, logs, old revisions, and deleted objects. A retention rule keeps the data for a period, then deletes it.

## Audit log export

The server can send the audit log to security systems as syslog or as JSON lines.

## IP allow lists

An organization can let its members sign in only from given IP address ranges.

## Logs

Refer to [Logs and diagnostics](logs.md).
