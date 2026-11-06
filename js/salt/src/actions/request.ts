/**
 * Salt bridge action: low-level HTTP request with full control.
 *
 * @module
 */

import { bridgeRequest } from "../bridge.ts";

interface RequestOptions {
  method: string;
  url: string;
  target?: unknown;
  swap?: string;
  body?: unknown;
  headers?: Record<string, string>;
}

/**
 * Perform an arbitrary HTTP request.
 *
 * Arguments: `[options]` where `options` is a JSON object string.
 */
export function request(event: Event, args: unknown[]): void {
  const [raw] = args as [string];
  const opts = JSON.parse(raw) as RequestOptions;

  const { body, headers } = encodeBody(opts.body, opts.headers);

  bridgeRequest({
    method: opts.method,
    url: opts.url,
    target: opts.target,
    swap: opts.swap,
    body,
    headers,
    event,
  });
}

function encodeBody(
  body: unknown,
  headers: Record<string, string> | undefined,
): { body: BodyInit | undefined; headers: Record<string, string> | undefined } {
  if (body === undefined || body === null) {
    return { body: undefined, headers };
  }

  if (typeof body === "string") {
    return { body, headers };
  }

  return {
    body: JSON.stringify(body),
    headers: { "Content-Type": "application/json", ...headers },
  };
}
