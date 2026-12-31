const channels = new Map();
/**
* Subscribe to a named channel.
*
* @returns An idempotent cleanup that removes the listener and drops empty
*   channel buckets.
*/
export function subscribe(channel, listener) {
  const bucket = channels.get(channel) ?? new Set();
  const entry = listener;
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
export function publish(channel, detail) {
  const bucket = channels.get(channel);
  if (!bucket) {
    return;
  }
  for (const listener of Array.from(bucket)) {
    try {
      listener(detail);
    } catch (error) {
      console.error("island channel listener failed:", error);
    }
  }
}
