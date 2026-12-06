import { Languages } from 'lucide-react';
import { lazy, Suspense } from 'react';

import { Button } from '@/components/ui/button';
import { useI18n } from '@/lib/i18n';

// The menu code loads right after first paint; until then the same button shows without it.
const LanguageMenu = lazy(() => import('@/components/language-menu'));

export function LanguageSwitcher() {
    const { locale, t } = useI18n();

    return (
        <Suspense
            fallback={
                <Button variant="ghost" size="sm" aria-label={t('language.label')}>
                    <Languages />
                    <span className="hidden sm:inline">{t(`language.${locale.lang}`)}</span>
                </Button>
            }
        >
            <LanguageMenu />
        </Suspense>
    );
}
