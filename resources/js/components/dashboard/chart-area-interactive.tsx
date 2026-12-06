import * as React from 'react';
import { Area, AreaChart, CartesianGrid, XAxis } from 'recharts';

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useIsMobile } from '@/hooks/use-mobile';
import { useI18n } from '@/lib/i18n';

export type ActivityDay = { date: string; parcels: number; rights: number };

const RANGES = [
    { value: '90d', days: 90, key: 'dashboard.last_3_months' },
    { value: '30d', days: 30, key: 'dashboard.last_30_days' },
    { value: '7d', days: 7, key: 'dashboard.last_7_days' },
];

export function ChartAreaInteractive({ activity }: { activity: ActivityDay[] }) {
    const isMobile = useIsMobile();
    const { t, locale } = useI18n();
    const [timeRange, setTimeRange] = React.useState('90d');

    React.useEffect(() => {
        if (isMobile) {
            setTimeRange('7d');
        }
    }, [isMobile]);

    const chartConfig = {
        parcels: { label: t('dashboard.series_parcels'), color: 'var(--primary)' },
        rights: { label: t('dashboard.series_rights'), color: 'var(--chart-2)' },
    } satisfies ChartConfig;

    const days = RANGES.find((range) => range.value === timeRange)?.days ?? 90;
    const filteredData = activity.slice(-days);
    const formatDate = (value: string, options: Intl.DateTimeFormatOptions) =>
        new Date(`${value}T00:00:00`).toLocaleDateString(locale.lang, options);

    return (
        <Card className="@container/card">
            <CardHeader className="flex-row items-start justify-between gap-2">
                <div className="flex flex-col gap-1.5">
                    <CardTitle>{t('dashboard.activity')}</CardTitle>
                    <CardDescription>{t('dashboard.activity_description')}</CardDescription>
                </div>
                <div>
                    <ToggleGroup
                        value={[timeRange]}
                        deselectable={false}
                        onValueChange={([value]) => value && setTimeRange(value)}
                        variant="outline"
                        className="hidden *:data-[slot=toggle-group-item]:px-4! @[767px]/card:flex"
                    >
                        {RANGES.map((range) => (
                            <ToggleGroupItem key={range.value} value={range.value}>
                                {t(range.key)}
                            </ToggleGroupItem>
                        ))}
                    </ToggleGroup>
                    <Select value={timeRange} onValueChange={(value) => value && setTimeRange(value)}>
                        <SelectTrigger
                            className="flex w-40 **:data-[slot=select-value]:block **:data-[slot=select-value]:truncate @[767px]/card:hidden"
                            size="sm"
                            aria-label={t('dashboard.activity')}
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent className="rounded-xl">
                            {RANGES.map((range) => (
                                <SelectItem key={range.value} value={range.value} className="rounded-lg">
                                    {t(range.key)}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </div>
            </CardHeader>
            <CardContent className="px-2 pt-4 sm:px-6 sm:pt-6">
                <ChartContainer config={chartConfig} className="aspect-auto h-[250px] w-full" dir="ltr">
                    <AreaChart data={filteredData}>
                        <defs>
                            <linearGradient id="fillParcels" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="var(--color-parcels)" stopOpacity={1.0} />
                                <stop offset="95%" stopColor="var(--color-parcels)" stopOpacity={0.1} />
                            </linearGradient>
                            <linearGradient id="fillRights" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="var(--color-rights)" stopOpacity={0.8} />
                                <stop offset="95%" stopColor="var(--color-rights)" stopOpacity={0.1} />
                            </linearGradient>
                        </defs>
                        <CartesianGrid vertical={false} />
                        <XAxis
                            dataKey="date"
                            reversed={locale.dir === 'rtl'}
                            tickLine={false}
                            axisLine={false}
                            tickMargin={8}
                            minTickGap={32}
                            tickFormatter={(value: string) => formatDate(value, { month: 'short', day: 'numeric' })}
                        />
                        <ChartTooltip
                            cursor={false}
                            content={
                                <ChartTooltipContent
                                    labelFormatter={(value) =>
                                        formatDate(typeof value === 'string' ? value : '', {
                                            month: 'short',
                                            day: 'numeric',
                                            year: 'numeric',
                                        })
                                    }
                                    indicator="dot"
                                />
                            }
                        />
                        <Area
                            dataKey="rights"
                            type="natural"
                            fill="url(#fillRights)"
                            stroke="var(--color-rights)"
                            stackId="a"
                        />
                        <Area
                            dataKey="parcels"
                            type="natural"
                            fill="url(#fillParcels)"
                            stroke="var(--color-parcels)"
                            stackId="a"
                        />
                    </AreaChart>
                </ChartContainer>
            </CardContent>
        </Card>
    );
}
