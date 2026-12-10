import { Link, usePage } from '@inertiajs/react';
import {
    IconActivity,
    IconAlarm,
    IconBook,
    IconDashboard,
    IconDeviceTablet,
    IconFolders,
    IconGavel,
    IconInbox,
    IconInnerShadowTop,
    IconListDetails,
    IconLock,
    IconMap,
    IconMapSearch,
    IconShieldCheck,
    IconUsers,
    IconUsersGroup,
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

export type Permission = 'administer' | 'handleEvidence' | 'requestLocks' | 'viewMap';

export type Permissions = Record<Permission, boolean>;

export type NavItem = { href: string; key: string; icon: Icon; needs?: Permission };

const REGISTER: NavItem[] = [
    { href: '/dashboard', key: 'nav.dashboard', icon: IconDashboard },
    { href: '/map', key: 'nav.map', icon: IconMapSearch, needs: 'viewMap' },
    { href: '/parties', key: 'nav.parties', icon: IconUsersGroup, needs: 'handleEvidence' },
    { href: '/folios', key: 'nav.folios', icon: IconBook, needs: 'handleEvidence' },
    { href: '/work-queue', key: 'nav.work_queue', icon: IconInbox, needs: 'handleEvidence' },
    { href: '/cases', key: 'nav.cases', icon: IconFolders, needs: 'handleEvidence' },
    { href: '/deadline-alerts', key: 'nav.deadline_alerts', icon: IconAlarm, needs: 'handleEvidence' },
    { href: '/parcel-locks', key: 'nav.parcel_locks', icon: IconLock, needs: 'requestLocks' },
    { href: '/rule-sets', key: 'nav.rule_sets', icon: IconGavel },
    { href: '/zoning-plans', key: 'nav.zoning', icon: IconMap },
];

const ADMINISTRATION: NavItem[] = [
    { href: '/users', key: 'nav.users', icon: IconUsers, needs: 'administer' },
    { href: '/admin-units', key: 'nav.admin_units', icon: IconMap, needs: 'administer' },
    { href: '/devices', key: 'nav.devices', icon: IconDeviceTablet, needs: 'administer' },
    { href: '/sync', key: 'nav.sync', icon: IconActivity, needs: 'administer' },
    { href: '/protected-layers', key: 'nav.protected_layers', icon: IconShieldCheck, needs: 'administer' },
    { href: '/case-types', key: 'nav.case_types', icon: IconListDetails, needs: 'administer' },
];

export function AppSidebar(props: React.ComponentProps<typeof Sidebar>) {
    const { t } = useI18n();
    const { can } = usePage<{ can: Permissions | null }>().props;
    const allowed = (items: NavItem[]) => items.filter((item) => !item.needs || can?.[item.needs]);
    const administration = allowed(ADMINISTRATION);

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
                <NavMain label={t('nav.work')} items={allowed(REGISTER)} quickCreate={can?.handleEvidence ?? false} />
                {administration.length > 0 && (
                    <NavMain label={t('nav.admin')} items={administration} className="mt-auto" />
                )}
            </SidebarContent>
            <SidebarFooter>
                <NavUser />
            </SidebarFooter>
        </Sidebar>
    );
}
