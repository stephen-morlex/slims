import { usePage } from '@inertiajs/react';

export type Locale = { lang: 'en' | 'ar'; dir: 'ltr' | 'rtl' };

type Dictionary = { [key: string]: string | Dictionary };

type Shared = { locale: Locale; t: Dictionary };

/** The session's language and a lookup for its strings; an unknown key shows as itself. */
export function useI18n() {
    const { locale, t: dictionary } = usePage<Shared>().props;

    function t(key: string): string {
        let value: string | Dictionary | undefined = dictionary;
        for (const part of key.split('.')) {
            value = typeof value === 'object' ? value[part] : undefined;
        }
        return typeof value === 'string' ? value : key;
    }

    return { locale, t };
}

/** Keeps <html lang dir> in step with the session's language, so Arabic lays out right to left. */
export function applyLocale(locale: Locale | undefined) {
    if (!locale || typeof document === 'undefined') {
        return;
    }
    document.documentElement.lang = locale.lang;
    document.documentElement.dir = locale.dir;
}
