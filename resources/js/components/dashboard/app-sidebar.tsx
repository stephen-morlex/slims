import { Link } from '@inertiajs/react';
import {
    IconActivity,
    IconDashboard,
    IconDeviceTablet,
    IconGavel,
    IconInnerShadowTop,
    IconLock,
    IconUsers,
    type Icon,
} from '@tabler/icons-react';
import * as React from 'react';

import { NavMain } from '@/components/dashboard/nav-main';
import { NavUser } from '@/components/dashboard/nav-user';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from '@/components/ui/sidebar';
import { useI18n } from '@/lib/i18n';

export type NavItem = { href: string; key: string; icon: Icon };

const REGISTER: NavItem[] = [
    { href: '/dashboard', key: 'nav.dashboard', icon: IconDashboard },
    { href: '/parcel-locks', key: 'nav.parcel_locks', icon: IconLock },
    { href: '/rule-sets', key: 'nav.rule_sets', icon: IconGavel },
];

const ADMINISTRATION: NavItem[] = [
    { href: '/users', key: 'nav.users', icon: IconUsers },
    { href: '/devices', key: 'nav.devices', icon: IconDeviceTablet },
    { href: '/sync', key: 'nav.sync', icon: IconActivity },
];

export function AppSidebar(props: React.ComponentProps<typeof Sidebar>) {
    const { t } = useI18n();

    return (
        <Sidebar collapsible="offcanvas" {...props}>
            <SidebarHeader>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton
                            render={<Link href="/dashboard" />}
                            className="data-[slot=sidebar-menu-button]:p-1.5!"
                        >
                            <IconInnerShadowTop className="size-5!" />
                            <span className="text-base font-semibold">{t('app.name')}</span>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarHeader>
            <SidebarContent>
                <NavMain label={t('nav.work')} items={REGISTER} quickCreate />
                <NavMain label={t('nav.admin')} items={ADMINISTRATION} className="mt-auto" />
            </SidebarContent>
            <SidebarFooter>
                <NavUser />
            </SidebarFooter>
        </Sidebar>
    );
}
