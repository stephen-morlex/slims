import { usePage } from '@inertiajs/react';

import { LanguageSwitcher } from '@/components/language-switcher';
import { Badge } from '@/components/ui/badge';
import { Separator } from '@/components/ui/separator';
import { SidebarTrigger } from '@/components/ui/sidebar';
import { useI18n } from '@/lib/i18n';

type TierSummary = { tier: 'county' | 'state' | 'national' | null; office: string };

export function SiteHeader({ title }: { title: string }) {
    const { t } = useI18n();
    const { tier } = usePage<{ tier: TierSummary }>().props;

    return (
        <header className="flex h-(--header-height) shrink-0 items-center gap-2 border-b transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-(--header-height)">
            <div className="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
                <SidebarTrigger className="-ms-1 rtl:-scale-x-100" />
                <Separator orientation="vertical" className="mx-2 data-[orientation=vertical]:h-4" />
                <h1 className="truncate text-base font-medium">{title}</h1>
                <div className="ms-auto flex items-center gap-2">
                    <Badge variant="secondary" title={`${t('tier.office')}: ${tier.office}`}>
                        {t(`tier.${tier.tier ?? 'unknown'}`)}
                    </Badge>
                    <LanguageSwitcher />
                </div>
            </div>
        </header>
    );
}
