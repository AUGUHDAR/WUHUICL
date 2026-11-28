if (!Array.prototype.at) {
    Object.defineProperty(Array.prototype, 'at', {
        configurable: true,
        writable: true,
        value(index: number) {
            const i = index < 0 ? this.length + index : index;
            return this[i];
        }
    });
}

if (!globalThis.structuredClone) {
    const clone = (value: unknown, seen: Map<object, unknown>): unknown => {
        if (value === null || typeof value !== 'object') return value;
        const prior = seen.get(value);
        if (prior) return prior;
        if (value instanceof Date) return new Date(value.getTime());
        if (value instanceof RegExp) return new RegExp(value.source, value.flags);
        if (value instanceof ArrayBuffer) return value.slice(0);
        if (ArrayBuffer.isView(value)) {
            const buffer = new ArrayBuffer(value.byteLength);
            new Uint8Array(buffer).set(
                new Uint8Array(value.buffer, value.byteOffset, value.byteLength)
            );
            if (value instanceof DataView) return new DataView(buffer);
            const View = value.constructor as new (buffer: ArrayBuffer) => unknown;
            return new View(buffer);
        }
        if (value instanceof Map) {
            const out = new Map();
            seen.set(value, out);
            value.forEach((item, key) => out.set(clone(key, seen), clone(item, seen)));
            return out;
        }
        if (value instanceof Set) {
            const out = new Set();
            seen.set(value, out);
            value.forEach((item) => out.add(clone(item, seen)));
            return out;
        }
        const out: Record<string, unknown> | unknown[] = Array.isArray(value) ? [] : {};
        seen.set(value, out);
        for (const [key, item] of Object.entries(value)) {
            (out as Record<string, unknown>)[key] = clone(item, seen);
        }
        return out;
    };
    Object.defineProperty(globalThis, 'structuredClone', {
        configurable: true,
        writable: true,
        value: <T>(value: T): T => clone(value, new Map()) as T
    });
}
