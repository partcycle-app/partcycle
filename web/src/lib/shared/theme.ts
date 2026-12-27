/** Theme picked on this device. "system" follows the device setting. */
export type ThemeChoice = 'system' | 'dark' | 'light';

const storageKey = 'theme';
const darkQuery = '(prefers-color-scheme: dark)';

export function readThemeChoice(storage: Pick<Storage, 'getItem'>): ThemeChoice {
	const stored = storage.getItem(storageKey);
	return stored === 'dark' || stored === 'light' ? stored : 'system';
}

export function resolveTheme(choice: ThemeChoice, systemDark: boolean): 'dark' | 'light' {
	switch (choice) {
		case 'dark':
		case 'light':
			return choice;
		case 'system':
			return systemDark ? 'dark' : 'light';
	}
}

/** Stores the choice and applies it right away. */
export function setThemeChoice(choice: ThemeChoice): void {
	if (choice === 'system') {
		localStorage.removeItem(storageKey);
	} else {
		localStorage.setItem(storageKey, choice);
	}
	apply();
}

function apply(): void {
	const theme = resolveTheme(readThemeChoice(localStorage), matchMedia(darkQuery).matches);
	document.documentElement.dataset.theme = theme;
	// The phone's status bar; app.html has the colour for each theme.
	const bar = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
	const color = bar?.dataset[theme];
	if (bar && color !== undefined) {
		bar.content = color;
	}
}

/**
 * Keeps <html data-theme> and the status bar colour in step with the device setting and with other tabs.
 * Returns a function that stops listening.
 */
export function watchTheme(): () => void {
	const media = matchMedia(darkQuery);
	const onStorage = (event: StorageEvent): void => {
		if (event.key === storageKey) {
			apply();
		}
	};
	media.addEventListener('change', apply);
	window.addEventListener('storage', onStorage);
	return () => {
		media.removeEventListener('change', apply);
		window.removeEventListener('storage', onStorage);
	};
}
