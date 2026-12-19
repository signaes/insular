/** Salt request action. @module */

import { bridgeRequest } from "../bridge.ts";
import { type ParseResult, fail, isObject, parseObject } from "../core.ts";

interface RequestOptions {
  method: string;
  url: string;
  target?: unknown;
  swap?: string;
  body?: unknown;
  headers?: Record<string, string>;
}

function parseHeaders(
  value: unknown,
  errors: string[],
): Record<string, string> | undefined {
  if (value === undefined) return undefined;
  if (!isObject(value)) {
    errors.push("bad headers");
    return undefined;
  }
  const headers: Record<string, string> = {};
  for (const [key, item] of Object.entries(value)) {
    if (typeof item === "string") headers[key] = item;
    else errors.push(`bad header ${key}`);
  }
  return headers;
}

/** Parse request options JSON. */
export function parseRequestOptions(raw: string): ParseResult<RequestOptions> {
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const object = parsed.value;
  const errors: string[] = [];
  const method =
    typeof object.method === "string"
      ? object.method
      : (errors.push("invalid method"), "");
  const url =
    typeof object.url === "string"
      ? object.url
      : (errors.push("invalid url"), "");
  const swap =
    object.swap === undefined || typeof object.swap === "string"
      ? object.swap
      : (errors.push("invalid swap"), undefined);
  const headers = parseHeaders(object.headers, errors);
  if (errors.length > 0) return fail(errors.join("; "));
  return {
    ok: true,
    value: {
      method,
      url,
      target: object.target,
      swap,
      body: object.body,
      headers,
    },
  };
}

/** Perform an HTTP request. */
export function request(event: Event, args: unknown[]): void {
  const [raw] = args;

  if (typeof raw !== "string") {
    console.error("insular: request action expects a JSON string");
    return;
  }

  const parsed = parseRequestOptions(raw);

  if (!parsed.ok) {
    console.error(`insular: request: ${parsed.error}`);
    return;
  }

  const opts = parsed.value;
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
  if (body === undefined || body === null) return { body: undefined, headers };

  if (typeof body === "string") return { body, headers };

  return {
    body: JSON.stringify(body),
    headers: { "Content-Type": "application/json", ...headers },
  };
}
