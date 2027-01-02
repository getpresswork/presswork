"""The EAN-13 barcode of an ISBN at its nominal size."""

from dataclasses import dataclass

MODULE_MM = 0.33
"""The width of the thinnest bar at 100 %."""
QUIET_LEFT, QUIET_RIGHT = 11, 7
BAR, GUARD = 57.8, 67.6
"""The heights of a bar and of a guard bar in modules. The digits stand between the guards."""
_LEFT = [
    "0001101",
    "0011001",
    "0010011",
    "0111101",
    "0100011",
    "0110001",
    "0101111",
    "0111011",
    "0110111",
    "0001011",
]
_LEFT_EVEN = [
    "0100111",
    "0110011",
    "0011011",
    "0100001",
    "0011101",
    "0111001",
    "0000101",
    "0010001",
    "0001001",
    "0010111",
]
_RIGHT = [
    "1110010",
    "1100110",
    "1101100",
    "1000010",
    "1011100",
    "1001110",
    "1010000",
    "1000100",
    "1001000",
    "1110100",
]
_PARITY = [
    "LLLLLL",
    "LLGLGG",
    "LLGGLG",
    "LLGGGL",
    "LGLLGG",
    "LGGLLG",
    "LGGGLL",
    "LGLGLG",
    "LGLGGL",
    "LGGLGL",
]
_DIGITS = 13


class IsbnError(ValueError):
    """The text is not an ISBN with 13 digits and a correct last digit."""


def digits_of(isbn: str) -> str:
    """Give the 13 digits of an ISBN.

    Raises:
        IsbnError: The number is not complete, or its last digit is wrong.
    """
    digits = isbn.replace("-", "").replace(" ", "")
    if len(digits) != _DIGITS or not digits.isdecimal():
        msg = f"“{isbn}” does not have 13 digits"
        raise IsbnError(msg)
    total = sum(int(digit) * (3 if index % 2 else 1) for index, digit in enumerate(digits[:12]))
    check = (10 - total % 10) % 10
    if check != int(digits[12]):
        msg = f"The last digit of “{isbn}” must be {check}"
        raise IsbnError(msg)
    return digits


@dataclass(frozen=True)
class Bar:
    """A black bar. The positions and the width are in modules from the left edge of the symbol."""

    left: float
    width: float
    is_guard: bool


def bars(isbn: str) -> list[Bar]:
    """Give the bars of the number, with the quiet zone on the left."""
    digits = [int(digit) for digit in digits_of(isbn)]
    modules = [(bit, True) for bit in "101"]
    for digit, parity in zip(digits[1:7], _PARITY[digits[0]], strict=True):
        modules += [(bit, False) for bit in (_LEFT if parity == "L" else _LEFT_EVEN)[digit]]
    modules += [(bit, True) for bit in "01010"]
    for digit in digits[7:]:
        modules += [(bit, False) for bit in _RIGHT[digit]]
    modules += [(bit, True) for bit in "101"]
    found: list[Bar] = []
    index = 0
    while index < len(modules):
        end = index
        if modules[index][0] == "1":
            while end < len(modules) and modules[end] == modules[index]:
                end += 1
            found.append(Bar(QUIET_LEFT + index, end - index, modules[index][1]))
        index = max(end, index + 1)
    return found


WIDTH = QUIET_LEFT + 95 + QUIET_RIGHT
"""The width of the symbol in modules, with the two quiet zones."""
DIGIT_PLACES = [
    QUIET_LEFT - 4.5,
    *(QUIET_LEFT + 6.5 + 7 * k for k in range(6)),
    *(QUIET_LEFT + 53.5 + 7 * k for k in range(6)),
]
"""The center of each digit in modules."""
