date-day = { $day } de { $month }
date-day-of-year = { $day } de { $month } de { $year }
date-month-of-year = { $month } de { $year }
date-and-time = { $date }, { $time }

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
