// Login: three 5-char segments auto-advance; submit on complete code or Enter.

const form = document.getElementById('login-form') as HTMLFormElement | null;
const hint = document.getElementById('hint')!;
const segments = Array.from(document.querySelectorAll<HTMLInputElement>('.seg'));

if (!form || !hint || segments.length !== 3) throw new Error('Bad login page');

const submitBtn = form.querySelector('button[type="submit"]') as HTMLButtonElement;

function code(): string {
	return segments.map((s) => s.value).join('-')
}

function refreshState() {
	const full = segments.every((s) => s.value.length === 5);
	submitBtn.disabled = !full;
	hint.textContent = full ? 'Press Enter to sign in' : '';
}

// Only allow [a-z0-9] per segment (keys are lowercase alnum with dashes).
for (const seg of segments) {
	seg.addEventListener('input', () => {
		seg.value = seg.value.toLowerCase().replace(/[^a-z0-9]/g, '').slice(0, 5);
		const idx = Number(seg.dataset.seg);
		if (seg.value.length === 5 && idx < 2) segments[idx + 1].focus();
		refreshState();
	})

	seg.addEventListener('keydown', ev => {
		const idx = Number(seg.dataset.seg);
		if (ev.key === 'Backspace' && seg.value === '' && idx > 0) {
			segments[idx - 1].focus();
			segments[idx - 1].value = segments[idx - 1].value.slice(0, -1);
			ev.preventDefault();
			refreshState();
		}
		if (ev.key === 'ArrowLeft' && idx > 0) segments[idx - 1].focus();
		if (ev.key === 'ArrowRight' && idx < 2) segments[idx + 1].focus();
		if (ev.key === 'Enter') {
			ev.preventDefault();
			form.requestSubmit();
		}
	})

	// Paste support: distribute a full 17-char code across the segments.
	seg.addEventListener('paste', ev => {
		const text = ev.clipboardData?.getData('text') ?? '';
		const clean = text.toLowerCase().replace(/[^a-z0-9-]/g, '');
		if (clean.length >= 5) {
			ev.preventDefault();
			const parts = clean.split('-');
			segments.forEach((s, i) => {
				s.value = (parts[i] ?? '').replace(/[^a-z0-9]/g, '').slice(0, 5);
			});
			segments[2].focus();
			refreshState();
		}
	})
}

form.addEventListener('submit', async ev => {
	ev.preventDefault();
	if (submitBtn.disabled) return

	submitBtn.disabled = true;
	hint.textContent = 'Checking…';
	hint.classList.remove('text-red-700');

	try {
		const res = await fetch('/login', {
			method: 'POST',
			credentials: 'include',
			headers: { 'Content-Type': 'text/plain' },
			body: code()
		});

		if (res.ok) {
			hint.textContent = 'Welcome back';
			segments.forEach((s) => s.classList.add('input-success'));
			setTimeout(() => (location.href = '/'), 350);
		} else if (res.status === 429) {
			hint.textContent = 'Too many attempts — wait a minute.';
			hint.classList.add('text-red-700');
			segments.forEach((s) => {
				s.classList.add('input-error');
				setTimeout(() => s.classList.remove('input-error'), 450);
			});
			submitBtn.disabled = false;
		} else {
			hint.textContent = 'Wrong code.';
			hint.classList.add('text-red-700');
			segments.forEach((s) => {
				s.classList.add('input-error');
				setTimeout(() => s.classList.remove('input-error'), 450);
			});
			segments.forEach((s) => (s.value = ''));
			segments[0].focus();
			refreshState();
		}
	} catch {
		hint.textContent = 'Network error — try again.';
		submitBtn.disabled = false;
	}
})

segments[0].focus({ preventScroll: true });
refreshState()
