import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { GROUP_TYPES, NATIONALITY_TYPES, StandingBadges, type ListedParty } from '@/components/parties/standing';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const EvidenceForm = lazy(() => import('@/components/parties/evidence-form'));
const MemberForm = lazy(() => import('@/components/parties/member-form'));

type Member = {
    group_party_id: string;
    group_name: string;
    member_party_id: string;
    member_name: string;
    member_type: string;
    role: string;
    share: number | null;
    created_at: string;
};

type Evidence = {
    id: string;
    kind: string;
    reference: string | null;
    witness_name: string | null;
    document_id: string | null;
    created_at: string;
};

type LinkedDocument = { id: string; doc_type: string; original_name: string; created_at: string };

export default function Show({
    party,
    members,
    evidence,
    documents,
    canRecord,
}: {
    party: ListedParty;
    members: Member[];
    evidence: Evidence[];
    documents: LinkedDocument[];
    canRecord: boolean;
}) {
    const { t, locale } = useI18n();
    const isPerson = party.party_type === 'person';
    const isGroup = GROUP_TYPES.includes(party.party_type);
    const ownMembers = members.filter((member) => member.group_party_id === party.id);
    const memberships = members.filter((member) => member.member_party_id === party.id);
    const date = (value: string) => new Date(value).toLocaleDateString(locale.lang);
    const share = (value: number | null) =>
        value === null ? '—' : value.toLocaleString(locale.lang, { style: 'percent', maximumFractionDigits: 2 });
    const showsIdentity = !isGroup || party.party_type === 'association';

    return (
        <AppLayout title={party.name}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle>{party.name}</CardTitle>
                        <CardDescription dir="ltr" className="text-start font-mono text-xs">
                            {party.id}
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid grid-cols-2 gap-4 text-sm md:grid-cols-3">
                            <div>
                                <dt className="text-muted-foreground">{t('party.type')}</dt>
                                <dd>{t(`party.types.${party.party_type}`)}</dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('party.standing')}</dt>
                                <dd>
                                    <StandingBadges party={party} />
                                </dd>
                            </div>
                            {NATIONALITY_TYPES.includes(party.party_type) && (
                                <div>
                                    <dt className="text-muted-foreground">
                                        {t(isPerson ? 'party.nationality' : 'party.registration_country')}
                                    </dt>
                                    <dd dir="ltr" className="text-start">
                                        {party.nationality}
                                    </dd>
                                </div>
                            )}
                            {isPerson && (
                                <div>
                                    <dt className="text-muted-foreground">{t('party.gender')}</dt>
                                    <dd>{t(`party.genders.${party.gender ?? 'unstated'}`)}</dd>
                                </div>
                            )}
                            {(party.national_id ?? party.registration_number) && (
                                <div>
                                    <dt className="text-muted-foreground">
                                        {t(isPerson ? 'party.national_id' : 'party.registration_number')}
                                    </dt>
                                    <dd dir="ltr" className="text-start font-mono">
                                        {party.national_id ?? party.registration_number}
                                    </dd>
                                </div>
                            )}
                            <div>
                                <dt className="text-muted-foreground">{t('party.office')}</dt>
                                <dd dir="ltr" className="text-start">
                                    {party.office_id}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('party.recorded_at')}</dt>
                                <dd>{date(party.created_at)}</dd>
                            </div>
                        </dl>
                        {!party.standing.is_citizen && (
                            <p className="mt-4 text-sm text-muted-foreground">{t('party.non_citizen_hint')}</p>
                        )}
                    </CardContent>
                </Card>

                {isGroup && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('party.members')}</CardTitle>
                            {party.standing.needs_trustees && (
                                <CardDescription className="text-destructive">
                                    {t('party.trustees_hint')}
                                </CardDescription>
                            )}
                        </CardHeader>
                        <CardContent className="space-y-6">
                            {ownMembers.length === 0 ? (
                                <p className="text-sm text-muted-foreground">{t('party.no_members')}</p>
                            ) : (
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>{t('party.name')}</TableHead>
                                            <TableHead>{t('party.role')}</TableHead>
                                            <TableHead>{t('party.share')}</TableHead>
                                            <TableHead>{t('party.recorded_at')}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {ownMembers.map((member) => (
                                            <TableRow key={`${member.member_party_id}-${member.role}`}>
                                                <TableCell>
                                                    <Link
                                                        href={`/parties/${member.member_party_id}`}
                                                        className="hover:underline"
                                                    >
                                                        {member.member_name}
                                                    </Link>
                                                </TableCell>
                                                <TableCell>{t(`party.roles.${member.role}`)}</TableCell>
                                                <TableCell className="tabular-nums">{share(member.share)}</TableCell>
                                                <TableCell>{date(member.created_at)}</TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            )}
                            {canRecord && (
                                <Suspense fallback={<Skeleton className="h-24 w-full" />}>
                                    <MemberForm partyId={party.id} />
                                </Suspense>
                            )}
                        </CardContent>
                    </Card>
                )}

                {memberships.length > 0 && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('party.memberships')}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <ul className="space-y-1 text-sm">
                                {memberships.map((membership) => (
                                    <li key={`${membership.group_party_id}-${membership.role}`}>
                                        <Link
                                            href={`/parties/${membership.group_party_id}`}
                                            className="font-medium hover:underline"
                                        >
                                            {membership.group_name}
                                        </Link>{' '}
                                        <span className="text-muted-foreground">
                                            {t(`party.roles.${membership.role}`)}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        </CardContent>
                    </Card>
                )}

                {showsIdentity && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('party.evidence')}</CardTitle>
                            <CardDescription>
                                {t(isPerson ? 'party.identity_hint_person' : 'party.identity_hint_body')}
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="space-y-6">
                            {evidence.length === 0 ? (
                                <p className="text-sm text-muted-foreground">{t('party.no_evidence')}</p>
                            ) : (
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>{t('party.kind')}</TableHead>
                                            <TableHead>
                                                {t('party.reference')} / {t('party.witness_name')}
                                            </TableHead>
                                            <TableHead>{t('party.document')}</TableHead>
                                            <TableHead>{t('party.recorded_at')}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {evidence.map((item) => (
                                            <TableRow key={item.id}>
                                                <TableCell>{t(`party.kinds.${item.kind}`)}</TableCell>
                                                <TableCell>
                                                    {item.witness_name ?? (
                                                        <span dir="ltr" className="font-mono">
                                                            {item.reference}
                                                        </span>
                                                    )}
                                                </TableCell>
                                                <TableCell>
                                                    {item.document_id ? (
                                                        <Link
                                                            href={`/documents/${item.document_id}`}
                                                            className="text-primary hover:underline"
                                                        >
                                                            {t('party.open')}
                                                        </Link>
                                                    ) : (
                                                        '—'
                                                    )}
                                                </TableCell>
                                                <TableCell>{date(item.created_at)}</TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            )}
                            {canRecord && (
                                <Suspense fallback={<Skeleton className="h-32 w-full" />}>
                                    <EvidenceForm partyId={party.id} isPerson={isPerson} />
                                </Suspense>
                            )}
                        </CardContent>
                    </Card>
                )}

                <Card>
                    <CardHeader>
                        <CardTitle>{t('party.documents')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {documents.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('party.no_documents')}</p>
                        ) : (
                            <ul className="space-y-1 text-sm">
                                {documents.map((document) => (
                                    <li key={document.id} className="flex justify-between gap-4">
                                        <Link
                                            href={`/documents/${document.id}`}
                                            className="text-primary hover:underline"
                                        >
                                            {document.original_name}
                                        </Link>
                                        <span className="text-muted-foreground">{date(document.created_at)}</span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
