"""The width of the spine of a paperback that IngramSpark prints.

IngramSpark does not publish a formula. Its spine calculator gives a width for a paper and an
even count of pages. Two groups of paper have one thickness for each page. For the other papers,
this module has widths from the calculator at steps of pages, and it calculates the widths
between them. The results agree with the calculator to 0.001 inch. The widths are from
2 January 2027.
"""

from bisect import bisect_left

_PAGES_IN_INCH = {
    "white 70": 368,
    "standard color 70": 368,
    "premium color": 385,
    "ultra premium color": 385,
}
"""The papers with one thickness for each page, and their largest count of pages."""
_MOST_PAGES = 900

_THOUSANDTHS = 1000


def _table(text: str) -> tuple[tuple[int, int], ...]:
    pairs = (pair.split(":") for pair in text.split())
    return tuple((int(pages), int(width)) for pages, width in pairs)


_WHITE_50 = _table("""
    18:37 20:41 30:62 40:83 50:104 60:124 70:145 80:166 90:186 100:207 110:229 120:254 130:278
    140:300 150:321 160:342 170:363 180:383 190:404 200:424 210:444 220:464 230:485 240:505
    250:526 260:547 270:567 280:588 290:608 300:629 310:649 320:669 330:689 340:709 350:728
    360:747 370:766 380:785 390:803 400:821 410:839 420:857 430:875 440:893 450:911 460:929
    470:947 480:966 490:985 500:1005 510:1025 520:1046 530:1068 540:1090 550:1113 560:1137
    570:1156 580:1175 590:1194 600:1213 610:1232 620:1250 630:1269 640:1288 650:1307 660:1326
    670:1345 680:1364 690:1382 700:1401 710:1420 720:1439 730:1458 740:1477 750:1495 760:1514
    770:1533 780:1552 790:1571 800:1590 810:1609 820:1627 830:1646 840:1665 850:1684 860:1703
    870:1722 880:1741 890:1759 900:1778 910:1797 920:1816 930:1835 940:1854 950:1873 960:1891
    970:1910 980:1929 990:1948 1000:1967 1010:1986 1020:2005 1030:2023 1040:2042 1050:2061
    1060:2080 1070:2099 1080:2118 1090:2136 1100:2155 1110:2174 1120:2193 1130:2212 1140:2231
    1150:2250 1160:2268 1170:2287 1180:2306 1190:2325 1200:2344
""")
_CREME = _table("""
    18:43 20:48 30:72 40:96 50:120 60:144 70:168 80:192 90:216 100:240 110:263 120:284 130:305
    140:327 150:348 160:370 170:392 180:414 190:436 200:458 210:480 220:502 230:524 240:545
    250:567 260:588 270:610 280:631 290:653 300:674 310:695 320:717 330:738 340:760 350:781
    360:803 370:824 380:846 390:868 400:890 410:912 420:934 430:957 440:979 450:1002 460:1024
    470:1047 480:1069 490:1092 500:1114 510:1137 520:1159 530:1182 540:1204 550:1226 560:1248
    570:1269 580:1291 590:1312 600:1333 610:1354 620:1375 630:1395 640:1416 650:1436 660:1456
    670:1476 680:1497 690:1517 700:1538 710:1559 720:1581 730:1603 740:1626 750:1650 760:1673
    770:1697 780:1720 790:1743 800:1767 810:1790 820:1814 830:1837 840:1860 850:1884 860:1907
    870:1931 880:1954 890:1977 900:2001 910:2024 920:2047 930:2071 940:2094 950:2118 960:2141
    970:2165 980:2188 990:2211 1000:2235 1010:2258 1020:2282 1030:2305 1040:2328 1050:2352
""")
_GROUNDWOOD = _table("""
    18:53 60:157 90:230 130:329 140:354 150:378 180:452 250:625 340:847 350:871 420:1044
    450:1118 510:1266 520:1290 540:1340 550:1364 640:1586 650:1611 750:1857 760:1882 800:1980
    840:2079 850:2104 900:2227
""")
"""Counts of pages with the width of their spine in thousandths of an inch."""

_TABLES = {
    "white 50": _WHITE_50,
    "standard color 50": _WHITE_50,
    "creme": _CREME,
    "groundwood": _GROUNDWOOD,
}

PAPERS = (*_PAGES_IN_INCH, *_TABLES)
"""The names of the papers."""
FEWEST_PAGES = 18


def most_pages(paper: str) -> int:
    """Give the largest count of pages of a paperback on this paper."""
    if paper in _PAGES_IN_INCH:
        return _MOST_PAGES
    return _TABLES[paper][-1][0]


def spine(paper: str, pages: int) -> float:
    """Give the width of the spine in inches. An odd count of pages gets one more page.

    Raises:
        ValueError: IngramSpark does not print a paperback with this count of pages on the paper.
    """
    pages += pages % 2
    if not FEWEST_PAGES <= pages <= most_pages(paper):
        message = (
            f"IngramSpark prints a paperback on {paper} paper with {FEWEST_PAGES} to "
            f"{most_pages(paper)} pages, not with {pages} pages."
        )
        raise ValueError(message)
    if paper in _PAGES_IN_INCH:
        return round(pages / _PAGES_IN_INCH[paper], 3)
    table = _TABLES[paper]
    at = bisect_left(table, (pages, 0))
    more_pages, more = table[at]
    if more_pages == pages:
        return more / _THOUSANDTHS
    fewer_pages, fewer = table[at - 1]
    width = fewer + (more - fewer) * (pages - fewer_pages) / (more_pages - fewer_pages)
    return round(width / _THOUSANDTHS, 3)
