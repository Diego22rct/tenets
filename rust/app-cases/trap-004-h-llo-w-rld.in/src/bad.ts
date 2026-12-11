interface OnlyOne {
  run(): void;
}

class Helper {
  ping() { return 1; }
}

export class BigClass implements OnlyOne {
  run() { const h = new Helper(); return h.ping(); }
  m1() { return 1; }
  m2() { return 2; }
  m3() { return 3; }
  m4() { return 4; }
  m5() { return 5; }
  m6() { return 6; }
  m7() { return 7; }
  m8() { return 8; }
  m9() { return 9; }
  m10() { return 10; }
}

export function deepNest(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean) {
  if (a) {
    if (b) {
      if (c) {
        if (d) {
          if (e) {
            return 1;
          }
        }
      }
    }
  }
  return 0;
}

export function dupOne(x: number) {
  const a = x + 1;
  const b = a * 2;
  const c = b - 3;
  return c;
}

export function dupTwo(y: number) {
  const p = y + 1;
  const q = p * 2;
  const r = q - 3;
  return r;
}
