/** Shapes only: every `d` and number, without how the file is formatted. */
export function shapes(source: string): string[] {
	return Array.from(source.matchAll(/<(?:path|circle|rect|ellipse|line)\b[^>]*>/g), ([tag]) =>
		tag
			.replace(/\s*\/?>$/, '')
			.split(/\s+(?=[a-z-]+=)/)
			.sort()
			.join(' ')
	);
}
