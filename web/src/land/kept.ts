/**
 * Work that is done once and shared by all who ask for it. Work that fails is forgotten, so that whoever asks next has it
 * tried again: one lost download must not lose a view for good.
 */
export function kept<K, V>(store: Map<K, Promise<V>>, key: K, make: () => Promise<V>): Promise<V> {
  let work = store.get(key);
  if (!work) {
    work = make().catch((error: unknown) => {
      store.delete(key);
      throw error;
    });
    store.set(key, work);
  }
  return work;
}

/** The same for a single piece of work. */
export function once<V>(make: () => Promise<V>): () => Promise<V> {
  const store = new Map<0, Promise<V>>();
  return () => kept(store, 0, make);
}
