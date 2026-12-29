import { describe, expect, it } from 'vitest';
import {
  Catalog,
  check,
  civil,
  comparable,
  create,
  day,
  events,
  importCopy,
  legacy,
  portable,
  project,
  shift,
  valid,
} from './model';
import { sample } from '../models';
describe('civil time and editions', () => {
  it.each([
    ['2024-03-01', -1, '2024-02-29'],
    ['2023-03-01', -1, '2023-02-28'],
    ['2024-12-31', 1, '2025-01-01'],
    ['2026-03-08', 1, '2026-03-09'],
    ['2026-11-01', 1, '2026-11-02'],
  ])('%s → %s', (s, n, answer) => {
    expect(shift(String(s), Number(n))).toBe(answer);
    expect(civil(day(String(s)))).toBe(s);
  });
  it('clamps calendar months without ISO conversion', () => {
    expect(shift('2024-01-31', 0, 1)).toBe('2024-02-29');
    expect(shift('2024-01-31', 0, -1)).toBe('2023-12-31');
    expect(valid('2023-02-29')).toBe(false);
    expect(valid('2024-13-01')).toBe(false);
  });
  it('does not fabricate publication, languages, numbers or work links', () => {
    const item = legacy({
      ...sample,
      metadata: { date: '2024-01-01', updatedAt: '2025-03-04' },
    });
    expect(item.head.workId).toBe(sample.article_id);
    expect([
      item.head.number,
      item.head.language,
      item.head.publishedDate,
    ]).toEqual(['', '', '']);
    expect(events(item.head).has('2024-01-01')).toBe(false);
  });
  it('indexes plans independently of revisions and publication', () => {
    const a = create('2026-05-30', 'zh');
    a.head.publishedDate = '2008-01-01';
    a.head.scheduledDate = '2030-12-01';
    a.head.number = 'A.31';
    const b = create('2026-07-01', 'en', a.head);
    const cat = new Catalog([a.head, b.head]);
    expect(cat.missing(a.head, ['zh', 'en', 'fr'])).toEqual(['fr']);
    expect(b.head.publishedDate).toBe('');
    expect(b.head.id).not.toBe(a.head.id);
    cat.put({
      ...a.head,
      updatedAt: '2027-02-03',
      scheduledDate: '2032-01-01',
    });
    expect(cat.dates.has('2030-12-01')).toBe(false);
    expect(cat.dates.get('2008-01-01')).toContain(a.head.id);
    expect(project(a).metadata.date).toBe('2008-01-01');
  });
  it('drops binding authority on transfer and rejects identity corruption', () => {
    const a = create('2024-02-29', 'fr');
    a.content.source_path = 'private';
    a.content.metadata._workbench_adopt_existing = true;
    expect(portable(a).content.source_path).toBeNull();
    expect(portable(a).content.metadata).toEqual({});
    expect(comparable(a)).toEqual(
      comparable({ ...a, head: { ...a.head, version: 2 } }),
    );
    expect(() => check({ ...a, head: { ...a.head, id: 'bad' } })).toThrow();
  });
  it('honours private metadata and keeps repeated conflicting transfers idempotent', async () => {
    const row = legacy({
      ...sample,
      metadata: { visibility: 'private', status: 'published' },
    });
    expect(row.head.status).toBe('private');
    const copy = await importCopy(row);
    expect(copy.head.status).toBe('private');
    expect(check(copy).head.id).not.toBe(row.head.id);
    expect(await importCopy(row)).toEqual(copy);
    row.content.body += 'changed';
    expect((await importCopy(row)).head.id).not.toBe(copy.head.id);
  });
});
