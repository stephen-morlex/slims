import { IconDotsVertical } from '@tabler/icons-react';
import { usePage } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import { SidebarMenu, SidebarMenuButton, SidebarMenuItem } from '@/components/ui/sidebar';

export type AuthUser = { name: string; email: string } | null;

// The menu code loads right after first paint; until then the same button shows without it.
const NavUserMenu = lazy(() => import('@/components/dashboard/nav-user-menu'));

function initials(name: string) {
    return name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase())
        .join('');
}

export function Identity({ user }: { user: NonNullable<AuthUser> }) {
    return (
        <>
            <Avatar className="h-8 w-8 rounded-lg">
                <AvatarFallback className="rounded-lg">{initials(user.name)}</AvatarFallback>
            </Avatar>
            <div className="grid flex-1 text-start text-sm leading-tight">
                <span className="truncate font-medium">{user.name}</span>
                <span className="truncate text-xs text-muted-foreground" dir="ltr">
                    {user.email}
                </span>
            </div>
        </>
    );
}

export function NavUser() {
    const { auth } = usePage<{ auth: AuthUser }>().props;

    if (!auth) {
        return null;
    }

    return (
        <SidebarMenu>
            <SidebarMenuItem>
                <Suspense
                    fallback={
                        <SidebarMenuButton size="lg">
                            <Identity user={auth} />
                            <IconDotsVertical className="ms-auto size-4" />
                        </SidebarMenuButton>
                    }
                >
                    <NavUserMenu user={auth} />
                </Suspense>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}
