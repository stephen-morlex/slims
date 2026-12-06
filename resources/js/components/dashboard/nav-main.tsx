import { Link, usePage } from '@inertiajs/react';
import { IconCirclePlusFilled } from '@tabler/icons-react';

import type { NavItem } from '@/components/dashboard/app-sidebar';
import {
    SidebarGroup,
    SidebarGroupContent,
    SidebarGroupLabel,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from '@/components/ui/sidebar';
import { useI18n } from '@/lib/i18n';

export function NavMain({
    label,
    items,
    quickCreate = false,
    className,
}: {
    label: string;
    items: NavItem[];
    quickCreate?: boolean;
    className?: string;
}) {
    const { t } = useI18n();
    const { url } = usePage();

    return (
        <SidebarGroup className={className}>
            <SidebarGroupLabel>{label}</SidebarGroupLabel>
            <SidebarGroupContent className="flex flex-col gap-2">
                {quickCreate && (
                    <SidebarMenu>
                        <SidebarMenuItem>
                            <SidebarMenuButton
                                render={<Link href="/documents/new" />}
                                tooltip={t('nav.add_evidence')}
                                className="min-w-8 bg-primary text-primary-foreground duration-200 ease-linear hover:bg-primary/90 hover:text-primary-foreground active:bg-primary/90 active:text-primary-foreground"
                            >
                                <IconCirclePlusFilled />
                                <span>{t('nav.add_evidence')}</span>
                            </SidebarMenuButton>
                        </SidebarMenuItem>
                    </SidebarMenu>
                )}
                <SidebarMenu>
                    {items.map((item) => (
                        <SidebarMenuItem key={item.href}>
                            <SidebarMenuButton
                                render={<Link href={item.href} />}
                                tooltip={t(item.key)}
                                isActive={url.startsWith(item.href)}
                            >
                                <item.icon />
                                <span>{t(item.key)}</span>
                            </SidebarMenuButton>
                        </SidebarMenuItem>
                    ))}
                </SidebarMenu>
            </SidebarGroupContent>
        </SidebarGroup>
    );
}
