"""Daily civil observances, NYSE full-day closures and Peru national holidays."""
from datetime import date, timedelta

DAY = timedelta(days=1)
NYSE = "https://www.nyse.com/trade/hours-calendars"
PERU = "https://www.gob.pe/feriados/historicos"


def easter(year):
    # Gregorian computus (Meeus/Jones/Butcher).
    a = year % 19
    b, c = divmod(year, 100)
    d, e = divmod(b, 4)
    f = (b + 8) // 25
    g = (b - f + 1) // 3
    h = (19 * a + b - d - g + 15) % 30
    i, k = divmod(c, 4)
    l = (32 + 2 * e + 2 * i - h - k) % 7
    m = (a + 11 * h + 22 * l) // 451
    month, zero_day = divmod(h + l - 7 * m + 114, 31)
    return date(year, month, zero_day + 1)


def weekday(year, month, weekday_no, occurrence):
    first = date(year, month, 1)
    return first + DAY * ((weekday_no - first.weekday()) % 7 + 7 * (occurrence - 1))


def observed(day):
    return day + DAY * {5: -1, 6: 1}.get(day.weekday(), 0)


def calendar(year):
    spring = easter(year)
    new_year, christmas = date(year, 1, 1), date(year, 12, 25)
    for day, title in [(new_year, "New Year’s Day"), (christmas, "Christmas Day")]:
        yield day, title, "Civil calendar", "Annual observance on its actual calendar date.", ""
    closures = [
        (weekday(year, 1, 0, 3), "Martin Luther King Jr. Day"),
        (weekday(year, 2, 0, 3), "Washington’s Birthday"),
        (spring - 2 * DAY, "Good Friday"),
        (date(year, 5, 31) - DAY * date(year, 5, 31).weekday(), "Memorial Day"),
        (observed(date(year, 7, 4)), "Independence Day"),
        (weekday(year, 9, 0, 1), "Labor Day"),
        (weekday(year, 11, 3, 4), "Thanksgiving"),
        (observed(christmas), "Christmas Day"),
    ]
    if new_year.weekday() != 5:
        closures.append((observed(new_year), "New Year’s Day"))
    if year >= 2022:
        closures.append((observed(date(year, 6, 19)), "Juneteenth"))
    for day in [date(2018, 12, 5), date(2025, 1, 9)]:
        if day.year == year:
            closures.append((day, "National Day of Mourning"))
    for day, title in closures:
        yield day, title, "NYSE", "United States · NYSE full-day closure.", NYSE
    fixed = [(1, 1, "Año Nuevo"), (5, 1, "Día del Trabajo"), (6, 29, "San Pedro y San Pablo"),
             (7, 28, "Fiestas Patrias"), (7, 29, "Fiestas Patrias"), (8, 30, "Santa Rosa de Lima"),
             (10, 8, "Combate de Angamos"), (11, 1, "Todos los Santos"),
             (12, 8, "Inmaculada Concepción"), (12, 25, "Navidad")]
    for first_year, month, day_no, title in [(2022, 12, 9, "Batalla de Ayacucho"),
                                             (2022, 8, 6, "Batalla de Junín"),
                                             (2023, 7, 23, "Día de la Fuerza Aérea"),
                                             (2024, 6, 7, "Batalla de Arica y Día de la Bandera")]:
        if year >= first_year:
            fixed.append((month, day_no, title))
    holidays = [(date(year, m, d), title) for m, d, title in fixed]
    holidays.extend([(spring - 3 * DAY, "Jueves Santo"), (spring - 2 * DAY, "Viernes Santo")])
    for day, title in holidays:
        yield day, title, "Perú", "Peru · national public holiday (local civil date).", PERU
