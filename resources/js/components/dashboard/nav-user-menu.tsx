import { Link } from '@inertiajs/react';
import { IconDotsVertical, IconLogout } from '@tabler/icons-react';

import { type AuthUser, Identity } from '@/components/dashboard/nav-user';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SidebarMenuButton, useSidebar } from '@/components/ui/sidebar';
import { useI18n } from '@/lib/i18n';

export default function NavUserMenu({ user }: { user: NonNullable<AuthUser> }) {
    const { isMobile } = useSidebar();
    const { t, locale } = useI18n();

    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <SidebarMenuButton
                        size="lg"
                        className="data-open:bg-sidebar-accent data-open:text-sidebar-accent-foreground"
                    />
                }
            >
                <Identity user={user} />
                <IconDotsVertical className="ms-auto size-4" />
            </DropdownMenuTrigger>
            <DropdownMenuContent
                className="w-(--anchor-width) min-w-56 rounded-lg"
                side={isMobile ? 'bottom' : locale.dir === 'rtl' ? 'left' : 'right'}
                align="end"
                sideOffset={4}
            >
                <DropdownMenuLabel className="p-0 font-normal">
                    <div className="flex items-center gap-2 px-1 py-1.5 text-start text-sm">
                        <Identity user={user} />
                    </div>
                </DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuItem render={<Link href="/logout" method="post" as="button" className="w-full" />}>
                    <IconLogout className="rtl:-scale-x-100" />
                    {t('nav.sign_out')}
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
