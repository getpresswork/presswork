# Spanish writes the day first in each country.
date-day = { $first ->
   *[day] { $day } de { $month }
}
date-day-of-year = { $first ->
   *[day] { $day } de { $month } de { $year }
}
date-short = { $first ->
   *[day] { $day } { $short }
}
date-short-of-year = { $first ->
   *[day] { $day } { $short } { $year }
}
date-month-of-year = { $month } de { $year }
date-and-time = { $date }, { $time }
date-form = { $first ->
    [month] MM/DD/AAAA
    [year] AAAA-MM-DD
   *[day] DD/MM/AAAA
}
time-morning = { $time }{ "\u00A0" }a.{ "\u00A0" }m.
time-afternoon = { $time }{ "\u00A0" }p.{ "\u00A0" }m.

month-1 = enero
month-2 = febrero
month-3 = marzo
month-4 = abril
month-5 = mayo
month-6 = junio
month-7 = julio
month-8 = agosto
month-9 = septiembre
month-10 = octubre
month-11 = noviembre
month-12 = diciembre

short-month-1 = ene
short-month-2 = feb
short-month-3 = mar
short-month-4 = abr
short-month-5 = may
short-month-6 = jun
short-month-7 = jul
short-month-8 = ago
short-month-9 = sept
short-month-10 = oct
short-month-11 = nov
short-month-12 = dic

weekday-1 = lun
weekday-2 = mar
weekday-3 = mié
weekday-4 = jue
weekday-5 = vie
weekday-6 = sáb
weekday-7 = dom

percent = { $number }{ "\u00A0" }%
money = { $currency ->
    [USD] { $number }{ "\u00A0" }US$
    [GBP] { $number }{ "\u00A0" }£
    [CAD] { $number }{ "\u00A0" }CA$
    [AUD] { $number }{ "\u00A0" }AU$
   *[EUR] { $number }{ "\u00A0" }€
}
decimal-mark = ,
thousands-mark = { "\u00A0" }
list-and = { $items } y { $last }
list-and-before-i = { $items } e { $last }
