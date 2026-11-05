/**
 * Tiny assertion helpers so tests have no third-party dependencies.
 *
 * @module
 */

export class AssertionError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "AssertionError";
  }
}

export function assert(condition: boolean, message = "assertion failed"): void {
  if (!condition) {
    throw new AssertionError(message);
  }
}

export function assertEquals<T>(
  actual: T,
  expected: T,
  message?: string,
): void {
  const actualJson = JSON.stringify(actual);
  const expectedJson = JSON.stringify(expected);

  if (actualJson !== expectedJson) {
    throw new AssertionError(
      message ?? `expected ${expectedJson}, got ${actualJson}`,
    );
  }
}

export function assertSame<T>(actual: T, expected: T, message?: string): void {
  if (actual !== expected) {
    throw new AssertionError(
      message ?? `expected same reference, got different`,
    );
  }
}

export function assertThrows(fn: () => void, message?: string): void {
  try {
    fn();
  } catch {
    return;
  }

  throw new AssertionError(message ?? "expected function to throw");
}
