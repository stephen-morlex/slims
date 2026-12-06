import { router } from '@inertiajs/react';
import { Languages } from 'lucide-react';

import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useI18n } from '@/lib/i18n';

export default function LanguageMenu() {
    const { locale, t } = useI18n();

    return (
        <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="ghost" size="sm" aria-label={t('language.label')} />}>
                <Languages />
                <span className="hidden sm:inline">{t(`language.${locale.lang}`)}</span>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
                <DropdownMenuLabel>{t('language.label')}</DropdownMenuLabel>
                <DropdownMenuRadioGroup
                    value={locale.lang}
                    onValueChange={(lang) => router.post('/locale', { locale: lang }, { preserveScroll: true })}
                >
                    <DropdownMenuRadioItem value="en" closeOnSelect>
                        English
                    </DropdownMenuRadioItem>
                    <DropdownMenuRadioItem value="ar" closeOnSelect>
                        العربية
                    </DropdownMenuRadioItem>
                </DropdownMenuRadioGroup>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
