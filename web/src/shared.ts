// Shared helpers for the explorer UI.
// Security note: all dynamic text is inserted via textContent — never innerHTML.

export interface Entry {
	name: string;
	path: string; // relative to data root, '/' separators
	is_file: boolean;
	size: number;
	modified: number; // unix seconds, 0 if unknown
}

export interface Payload {
	path: string;
	files: Entry[];
}

/** Split the current URL path into non-empty segments. */
export function pathSegments(urlPath: string): string[] {
	return urlPath.split('/').filter((s) => s.length > 0);
}

/** Format a byte count as a short human string. */
export function formatSize(bytes: number): string {
	if (bytes < 1024) return `${bytes} B`;
	const units = ['KiB', 'MiB', 'GiB', 'TiB'];
	let value = bytes;
	let unit = 'B';
	for (const u of units) {
		if (value < 1024) break;
		value /= 1024;
		unit = u;
	}
	return `${value.toFixed(value >= 100 || Number.isInteger(value) ? 0 : 1)} ${unit}`;
}

/** Format a unix timestamp as a locale date string. */
export function formatDate(unixSeconds: number): string {
	if (!unixSeconds) return '—';
	const d = new Date(unixSeconds * 1000);
	return d.toLocaleDateString(undefined, {
		year: 'numeric',
		month: 'short',
		day: 'numeric'
	});
}

/** Escape a string for safe use inside an attribute built by string concat. */
export function encodePath(rel: string): string {
	return rel
		.split('/')
		.map((s) => encodeURIComponent(s))
		.join('/');
}
const SVG_FOLDER = `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
	stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
	<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>
</svg>`;

const SVG_FILE = `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
	stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
	<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/>
	<path d="M14 2v4a2 2 0 0 0 2 2h4"/>
</svg>`;

const SVG_IMAGE = `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
	stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
	<rect width="18" height="18" x="3" y="3" rx="2"/>
	<circle cx="9" cy="9" r="2"/>
	<path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>
</svg>`;

function iconFor(entry: Entry): string {
	if (!entry.is_file) return SVG_FOLDER;
	if (/\.(png|jpe?g|gif|webp|avif|svg|bmp|ico)$/i.test(entry.name)) return SVG_IMAGE;
	return SVG_FILE;
}

/**
 * Build a file/folder row element. All dynamic values go through
 * textContent to prevent XSS from file names.
 */
export function buildRow(entry: Entry): HTMLAnchorElement {
	const a = document.createElement('a');
	// entry.path already starts with '/'; encode each segment for the URL.
	a.href = encodePath(entry.path);
	// grid-cols with minmax(0,1fr) so long names truncate instead of overflowing.
	a.className =
		'row-in group grid grid-cols-[auto_minmax(0,1fr)_auto] sm:grid-cols-[auto_minmax(0,1fr)_auto_auto] ' +
		'items-center gap-2.5 sm:gap-3 px-3 py-3 sm:py-2.5 rounded-lg ' +
		'hover:bg-black/5 active:bg-black/10 focus-visible:outline-2 focus-visible:outline-black ' +
		'transition-colors [-webkit-tap-highlight-color:transparent]';

	const icon = document.createElement('span');
	icon.className = 'shrink-0 ' + (entry.is_file ? 'text-black/50 group-hover:text-black' : 'text-black');
	icon.innerHTML = iconFor(entry);

	const name = document.createElement('span');
	name.className = (entry.is_file ? '' : 'font-medium ') + 'truncate min-w-0';
	name.textContent = entry.name; // safe: textContent, not innerHTML

	const meta = document.createElement('span');
	meta.className = 'text-xs text-black/50 tabular-nums hidden sm:block text-right shrink-0';
	meta.textContent = entry.is_file ? formatSize(entry.size) : '—';

	const date = document.createElement('span');
	date.className = 'text-xs text-black/40 tabular-nums hidden md:block text-right w-24 shrink-0';
	date.textContent = formatDate(entry.modified);

	a.append(icon, name, meta, date);
	return a;
}
