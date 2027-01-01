date-day = { $first ->
    [month] { $month } { $day }
   *[day] { $day } { $month }
}
date-day-of-year = { $first ->
    [month] { $month } { $day }, { $year }
   *[day] { $day } { $month } { $year }
}
date-short = { $first ->
    [month] { $short } { $day }
   *[day] { $day } { $short }
}
date-short-of-year = { $first ->
    [month] { $short } { $day }, { $year }
   *[day] { $day } { $short } { $year }
}
date-month-of-year = { $month } { $year }
date-and-time = { $date }, { $time }
date-form = { $first ->
    [month] MM/DD/YYYY
    [year] YYYY-MM-DD
   *[day] DD/MM/YYYY
}
time-morning = { $time }{ "\u00A0" }AM
time-afternoon = { $time }{ "\u00A0" }PM

month-1 = January
month-2 = February
month-3 = March
month-4 = April
month-5 = May
month-6 = June
month-7 = July
month-8 = August
month-9 = September
month-10 = October
month-11 = November
month-12 = December

short-month-1 = Jan
short-month-2 = Feb
short-month-3 = Mar
short-month-4 = Apr
short-month-5 = May
short-month-6 = Jun
short-month-7 = Jul
short-month-8 = Aug
short-month-9 = Sep
short-month-10 = Oct
short-month-11 = Nov
short-month-12 = Dec

weekday-1 = Mon
weekday-2 = Tue
weekday-3 = Wed
weekday-4 = Thu
weekday-5 = Fri
weekday-6 = Sat
weekday-7 = Sun

percent = { $number }%
money = { $currency ->
    [USD] ${ $number }
    [GBP] £{ $number }
    [CAD] CA${ $number }
    [AUD] A${ $number }
   *[EUR] €{ $number }
}
decimal-mark = .
thousands-mark = ,
list-and = { $items } and { $last }
list-and-before-i = { $items } and { $last }
