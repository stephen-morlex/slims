import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import AppLayout from '@/components/AppLayout';
import { formatDate } from '@/components/cases/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

type Section = 'mine' | 'confirm' | 'unassigned';

type Queue = { key: string; role_code: string; role_name: string; jurisdiction_path: string | null };

type Item = {
    number: string;
    case_type: string;
    jurisdiction_path: string;
    summary: string;
    current_step: string;
    section: Section;
    next_subject: string;
    next_due_at: string;
    overdue: boolean;
    due_soon: boolean;
    queues: string[];
};

interface Props {
    queues: Queue[];
    items: Item[];
    userId: number;
}

const SECTIONS: Section[] = ['mine', 'confirm', 'unassigned'];

export default function Index({ queues, items, userId }: Props) {
    const { t, locale } = useI18n();
    const [section, setSection] = useState<Section | 'all'>('all');
    const [queue, setQueue] = useState('');

    const inQueue = items.filter((item) => queue === '' || item.queues.includes(queue));
    const shown = inQueue.filter((item) => section === 'all' || item.section === section);
    const count = (wanted: Section) => inQueue.filter((item) => item.section === wanted).length;

    function take(number: string) {
        router.post(`/cases/${number}/assignment`, { assignee_id: userId }, { preserveScroll: true });
    }

    return (
        <AppLayout title={t('work_queue.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('work_queue.hint')}</p>

                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        size="sm"
                        variant={section === 'all' ? 'default' : 'outline'}
                        onClick={() => setSection('all')}
                    >
                        {t('work_queue.all')} <span className="tabular-nums">{inQueue.length}</span>
                    </Button>
                    {SECTIONS.map((name) => (
                        <Button
                            key={name}
                            size="sm"
                            variant={section === name ? 'default' : 'outline'}
                            onClick={() => setSection(name)}
                        >
                            {t(`work_queue.sections.${name}`)} <span className="tabular-nums">{count(name)}</span>
                        </Button>
                    ))}
                    <Badge variant="destructive" className="tabular-nums">
                        {t('work_queue.overdue')}: {inQueue.filter((item) => item.overdue).length}
                    </Badge>
                    {queues.length > 1 && (
                        <NativeSelect
                            aria-label={t('work_queue.queue')}
                            size="sm"
                            wrapperClassName="ms-auto w-64"
                            value={queue}
                            onChange={(event) => setQueue(event.target.value)}
                        >
                            <NativeSelectOption value="">{t('work_queue.all_queues')}</NativeSelectOption>
                            {queues.map((item) => (
                                <NativeSelectOption key={item.key} value={item.key}>
                                    {item.role_name} · {item.jurisdiction_path ?? t('work_queue.national')}
                                </NativeSelectOption>
                            ))}
                        </NativeSelect>
                    )}
                </div>

                <Card>
                    <CardContent>
                        {shown.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('work_queue.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('cases.number')}</TableHead>
                                        <TableHead>{t('cases.type')}</TableHead>
                                        <TableHead>{t('cases.jurisdiction')}</TableHead>
                                        <TableHead>{t('cases.step')}</TableHead>
                                        <TableHead>{t('work_queue.next_due')}</TableHead>
                                        <TableHead>{t('work_queue.about')}</TableHead>
                                        <TableHead>{t('work_queue.state')}</TableHead>
                                        <TableHead />
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {shown.map((item) => (
                                        <TableRow key={item.number}>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                <Link href={`/cases/${item.number}`} className="underline">
                                                    {item.number}
                                                </Link>
                                            </TableCell>
                                            <TableCell>{t(`cases.types.${item.case_type}`)}</TableCell>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                {item.jurisdiction_path}
                                            </TableCell>
                                            <TableCell>{t(`cases.step_names.${item.current_step}`)}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {formatDate(item.next_due_at, locale.lang)}
                                            </TableCell>
                                            <TableCell className="whitespace-normal">
                                                {item.next_subject === 'step'
                                                    ? t('work_queue.step_deadline')
                                                    : t(`deadlines.periods.${item.next_subject}`)}
                                            </TableCell>
                                            <TableCell>
                                                {item.overdue ? (
                                                    <Badge variant="destructive">{t('work_queue.overdue')}</Badge>
                                                ) : item.due_soon ? (
                                                    <Badge variant="secondary">{t('deadlines.states.due_soon')}</Badge>
                                                ) : (
                                                    <Badge variant="outline">{t('work_queue.on_time')}</Badge>
                                                )}
                                                <span className="ms-2 text-xs text-muted-foreground">
                                                    {t(`work_queue.sections.${item.section}`)}
                                                </span>
                                            </TableCell>
                                            <TableCell className="text-end">
                                                {item.section === 'unassigned' && (
                                                    <Button
                                                        size="sm"
                                                        variant="outline"
                                                        onClick={() => take(item.number)}
                                                    >
                                                        {t('work_queue.take')}
                                                    </Button>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
