"""Calculates soft moves and the view of the camera."""

WIDE = (600.0, 296.0, 1.0)
ARC = 0.35
ACROSS = 1280


def eased(share):
    """Starts and stops softly. The speed and its change are zero at both ends."""
    share = min(1.0, max(0.0, share))
    return share**3 * (10 - 15 * share + 6 * share * share)


def arrived(share):
    """Starts fast and stops softly."""
    share = min(1.0, max(0.0, share))
    return 1 - (1 - share) ** 4


def between(view, to, share):
    """Gives a view on the way. A view is a place in the window and a zoom. On a long
    way the camera goes back a little, and the picture stays easy to follow."""
    if share >= 1:
        return tuple(to)
    far = ((to[0] - view[0]) ** 2 + (to[1] - view[1]) ** 2) ** 0.5 / ACROSS
    wide = (1 - share) / view[2] + share / to[2] + 4 * share * (1 - share) * ARC * far
    return (
        view[0] + (to[0] - view[0]) * share,
        view[1] + (to[1] - view[1]) * share,
        1 / wide,
    )


def camera_at(moves, time):
    """Gives the view of the camera in the shots. A move without a length is a cut."""
    view = WIDE
    for start, length, to in moves:
        if time < start:
            break
        view = between(view, to, eased((time - start) / length) if length else 1)
    return view


def view_of(clip, time):
    """Gives the view of a clip. It stands still, goes to the result, and stands still."""
    at, length = clip["move"]
    return between(clip["from"], clip["to"], eased((time - at) / length))


def rests_of(moves, start, end, least=500):
    """Gives a time in each part of a shot in which the camera stands still."""
    ends = [0, *(at + length for at, length, _ in moves)]
    starts = [*(at for at, _, _ in moves), end]
    rests = [(max(start, first), min(end, last)) for first, last in zip(ends, starts)]
    return [(first + last) // 2 for first, last in rests if last - first >= least]
