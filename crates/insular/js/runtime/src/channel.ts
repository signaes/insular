/**
 * Cross-island channels: a module-scoped publish/subscribe registry so islands
 * can coordinate without document-level globals or DOM listeners.
 *
 * @module
 */

/** Callback invoked when a value is published on a channel. */
export type ChannelListener<T = unknown> = (detail: T) => void;

const channels = new Map<string, Set<ChannelListener<unknown>>>();

/**
 * Subscribe to a named channel.
 *
 * @returns An idempotent cleanup that removes the listener and drops empty
 *   channel buckets.
 */
export function subscribe<T = unknown>(
  channel: string,
  listener: ChannelListener<T>,
): () => void {
  const bucket = channels.get(channel) ?? new Set<ChannelListener<unknown>>();
  const entry = listener as ChannelListener<unknown>;

  bucket.add(entry);
  channels.set(channel, bucket);
  let active = true;

  return () => {
    if (!active) {
      return;
    }

    active = false;
    bucket.delete(entry);

    if (bucket.size === 0) {
      channels.delete(channel);
    }
  };
}

/**
 * Publish a value to every current subscriber of a channel, in subscription
 * order. Listener errors are reported and never stop the remaining listeners.
 */
export function publish<T = unknown>(channel: string, detail?: T): void {
  const bucket = channels.get(channel);

  if (!bucket) {
    return;
  }

  for (const listener of Array.from(bucket)) {
    try {
      listener(detail as T);
    } catch (error) {
      console.error("island channel listener failed:", error);
    }
  }
}
