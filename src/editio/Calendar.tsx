import { useRef } from 'react';
import { civil, day, monday, shift, type Catalog } from './model';

export function Calendar({
  date,
  catalog,
  select,
  locale,
}: {
  date: string;
  catalog: Catalog;
  select: (date: string) => void;
  locale: string;
}) {
  const first = date.slice(0, 8) + '01';
  const today = civil(),
    start = monday(first);
  const grid = useRef<HTMLDivElement>(null);
  const days = Array.from({ length: 42 }, (_, i) => shift(first, i - start));
  if (days[35].slice(0, 7) !== date.slice(0, 7)) days.splice(35);
  const weekdays = locale.startsWith('zh')
    ? ['一', '二', '三', '四', '五', '六', '日']
    : ['M', 'T', 'W', 'T', 'F', 'S', 'S'];
  return (
    <section className="calendar" aria-label="月历">
      <div className="month">
        <h2>
          {day(date).toLocaleDateString(locale, {
            year: 'numeric',
            month: 'long',
          })}
        </h2>
        <button aria-label="上一月" onClick={() => select(shift(date, 0, -1))}>
          ‹
        </button>
        <button className="today" onClick={() => select(today)}>
          今天
        </button>
        <button aria-label="下一月" onClick={() => select(shift(date, 0, 1))}>
          ›
        </button>
      </div>
      <div className="week">
        {weekdays.map((d, i) => (
          <span key={i}>{d}</span>
        ))}
      </div>
      <div
        className="days"
        ref={grid}
        onKeyDown={(e) => {
          const moves: Record<string, number> = {
            ArrowLeft: -1,
            ArrowRight: 1,
            ArrowUp: -7,
            ArrowDown: 7,
            Home: -monday(date),
            End: 6 - monday(date),
          };
          if (
            !Object.hasOwn(moves, e.key) &&
            !['PageUp', 'PageDown'].includes(e.key)
          )
            return;
          e.preventDefault();
          select(
            shift(
              date,
              moves[e.key] ?? 0,
              e.key === 'PageUp' ? -1 : e.key === 'PageDown' ? 1 : 0,
            ),
          );
          requestAnimationFrame(() =>
            grid.current
              ?.querySelector<HTMLButtonElement>('[tabindex="0"]')
              ?.focus(),
          );
        }}
      >
        {days.map((d, i) => {
          const count = catalog.dates.get(d)?.size ?? 0;
          return (
            <button
              key={i}
              tabIndex={date === d ? 0 : -1}
              data-date={d}
              aria-label={d + ' · ' + count + ' 个版本'}
              aria-pressed={date === d}
              aria-current={today === d ? 'date' : undefined}
              className={d.slice(0, 7) === date.slice(0, 7) ? '' : 'outside'}
              onClick={() => select(d)}
            >
              <span>{Number(d.slice(-2))}</span>
              {count > 0 && <small>{count}</small>}
            </button>
          );
        })}
      </div>
    </section>
  );
}
