date-day = { $day } { $month }
date-day-of-year = { $day } { $month } { $year }
date-month-of-year = { $month } { $year }
date-and-time = { $date }, { $time }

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
