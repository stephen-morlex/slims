import * as React from 'react';

import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';

// Loaded on demand by SidebarMenuButton: the popup code is large and only an icon-width sidebar shows tooltips.
export default function SidebarMenuTooltip({
    button,
    ...content
}: React.ComponentProps<typeof TooltipContent> & { button: React.ReactElement }) {
    return (
        <Tooltip>
            <TooltipTrigger render={button} />
            <TooltipContent side="right" align="center" {...content} />
        </Tooltip>
    );
}
