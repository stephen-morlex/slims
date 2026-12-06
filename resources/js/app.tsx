import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { applyLocale, type Locale } from './lib/i18n';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

if (typeof document !== 'undefined') {
    router.on('navigate', (event) => {
        applyLocale(event.detail.page.props.locale as Locale | undefined);
    });
    // Switching language posts and redirects back to the same URL, which fires no 'navigate'.
    router.on('success', (event) => {
        applyLocale(event.detail.page.props.locale as Locale | undefined);
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
