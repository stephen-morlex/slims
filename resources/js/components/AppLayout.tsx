import { usePage } from '@inertiajs/react';
import { TriangleAlert } from 'lucide-react';
import type { CSSProperties, ReactNode } from 'react';

import { AppSidebar } from '@/components/dashboard/app-sidebar';
import { SiteHeader } from '@/components/dashboard/site-header';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { SidebarInset, SidebarProvider } from '@/components/ui/sidebar';
import { useI18n } from '@/lib/i18n';

type TierSummary = { problems: string[] };

export default function AppLayout({
    title,
    children,
    bare = false,
}: {
    title: string;
    children: ReactNode;
    /** The dashboard lays out its own full-width sections. */
    bare?: boolean;
}) {
    const { tier } = usePage<{ tier: TierSummary }>().props;
    const { t, locale } = useI18n();

    return (
        <SidebarProvider
            style={
                {
                    '--sidebar-width': 'calc(var(--spacing) * 64)',
                    '--header-height': 'calc(var(--spacing) * 12)',
                } as CSSProperties
            }
        >
            <AppSidebar variant="inset" side={locale.dir === 'rtl' ? 'right' : 'left'} />
            <SidebarInset>
                <SiteHeader title={title} />
                <div className="@container/main flex flex-1 flex-col gap-4 py-4 md:gap-6 md:py-6">
                    {tier.problems.length > 0 && (
                        <div className="px-4 lg:px-6">
                            <Alert variant="destructive">
                                <TriangleAlert />
                                <AlertTitle>{t('tier.problems')}</AlertTitle>
                                <AlertDescription>
                                    <ul className="list-disc ps-4">
                                        {tier.problems.map((problem) => (
                                            <li key={problem} dir="ltr">
                                                {problem}
                                            </li>
                                        ))}
                                    </ul>
                                </AlertDescription>
                            </Alert>
                        </div>
                    )}
                    {bare ? children : <div className="px-4 lg:px-6">{children}</div>}
                </div>
            </SidebarInset>
        </SidebarProvider>
    );
}

export { FieldError } from '@/components/field-error';
