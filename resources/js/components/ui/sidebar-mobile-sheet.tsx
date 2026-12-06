import * as React from 'react';

import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet';

// Loaded on demand by Sidebar so desktop pages never download the drawer.
export default function SidebarMobileSheet({
    side,
    open,
    onOpenChange,
    width,
    children,
}: {
    side: 'left' | 'right';
    open: boolean;
    onOpenChange: (open: boolean) => void;
    width: string;
    children: React.ReactNode;
}) {
    return (
        <Sheet side={side} open={open} onOpenChange={onOpenChange}>
            <SheetContent
                data-sidebar="sidebar"
                data-mobile="true"
                className="bg-sidebar text-sidebar-foreground w-(--sidebar-width) p-0 [&>button]:hidden"
                style={
                    {
                        '--sidebar-width': width,
                    } as React.CSSProperties
                }
            >
                <SheetHeader className="sr-only">
                    <SheetTitle>Sidebar</SheetTitle>
                    <SheetDescription>Displays the mobile sidebar.</SheetDescription>
                </SheetHeader>
                <div className="flex h-full w-full flex-col">{children}</div>
            </SheetContent>
        </Sheet>
    );
}
