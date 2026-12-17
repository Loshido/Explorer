import { buildRow, pathSegments, type Entry, type Payload } from '../shared';

const breadcrumb = document.getElementById('breadcrumb')!;
const rows = document.getElementById('rows')!;
const status = document.getElementById('status')!;
const filter = document.getElementById('filter') as HTMLInputElement | null;
const logoutBtn = document.getElementById('logout');

if (!breadcrumb || !rows || !status) throw new Error('Missing layout elements');

// --- Breadcrumb -----------------------------------------------------------

function buildBreadcrumb() {
	breadcrumb.textContent = '';
	const segments = pathSegments(location.pathname);

	const root = document.createElement('a');
	root.href = '/';
	root.className = 'px-2 py-1.5 rounded-md hover:bg-black/10 active:bg-black/20 truncate max-w-28 sm:max-w-40 shrink-0';
	root.textContent = 'root';
	breadcrumb.appendChild(root);

	segments.forEach((seg, i) => {
		const sep = document.createElement('span');
		sep.className = 'text-black/40 select-none shrink-0';
		sep.textContent = '/';
		breadcrumb.appendChild(sep);

		const href = '/' + segments.slice(0, i + 1).map(encodeURIComponent).join('/');
		const a = document.createElement('a');
		a.href = href;
		a.className =
			'px-2 py-1.5 rounded-md hover:bg-black/10 active:bg-black/20 truncate max-w-36 sm:max-w-52 shrink-0 ' +
			(i === segments.length - 1 ? 'font-bold' : '');
		a.textContent = seg; // safe
		breadcrumb.appendChild(a);
	})

	const last = segments.at(-1);
	if (segments.length > 0 && last) {
		document.title = `Explorer — ${last}`;
	}
}

// --- Listing --------------------------------------------------------------

let allEntries: Entry[] = [];

function render(entries: Entry[]) {
	rows.textContent = '';
	if (entries.length === 0) {
		status.textContent = allEntries.length === 0 ? 'This folder is empty.' : 'No matches.';
		return
	}
	status.textContent = `${entries.length} item${entries.length === 1 ? '' : 's'}`;
	const frag = document.createDocumentFragment();
	for (const e of entries) frag.appendChild(buildRow(e));
	rows.appendChild(frag);
}

function applyFilter() {
	const q = (filter?.value ?? '').trim().toLowerCase();
	if (!q) {
		render(allEntries);
		return
	}
	render(allEntries.filter((e) => e.name.toLowerCase().includes(q)));
}

async function load() {
	status.textContent = 'Loading…';
	rows.textContent = '';
	// Skeleton rows for perceived performance.
	for (let i = 0; i < 6; i++) {
		const sk = document.createElement('div');
		sk.className = 'skeleton h-10 rounded-lg bg-black/10 my-0.5';
		rows.appendChild(sk);
	}

	try {
		const base = location.pathname.endsWith('/') ? location.pathname.slice(0, -1) : location.pathname;
		const res = await fetch('/_payload' + (base === '' ? '/' : base), {
			credentials: 'include'
		});
		if (res.status === 401 || res.status === 403) {
			location.href = '/login';
			return
		}
		if (!res.ok) {
			status.textContent = 'Could not load this folder.';
			rows.textContent = '';
			return
		}
		const data = (await res.json()) as Payload;
		allEntries = data.files;
		applyFilter();
	} catch {
		status.textContent = 'Network error.';
		rows.textContent = '';
	}
}

filter?.addEventListener('input', applyFilter);

logoutBtn?.addEventListener('click', async () => {
	await fetch('/logout', { method: 'POST', credentials: 'include' });
	// After logout, "/" serves the login page — go to the homepage as asked.
	location.href = '/';
})

buildBreadcrumb();
load();
