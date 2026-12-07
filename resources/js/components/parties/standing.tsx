import { Badge } from '@/components/ui/badge';
import { useI18n } from '@/lib/i18n';

export const PARTY_TYPES = [
    'person',
    'community',
    'clan',
    'family',
    'association',
    'company',
    'government_body',
] as const;

export type PartyType = (typeof PARTY_TYPES)[number];

/** Customary groups and associations hold land through named trustees or members (BR-PAR-03). */
export const GROUP_TYPES: PartyType[] = ['community', 'clan', 'family', 'association'];

/** Parties whose nationality (or country of registration) decides what they may hold (BR-PAR-02). */
export const NATIONALITY_TYPES: PartyType[] = ['person', 'company', 'association'];

export type Standing = { identity_proven: boolean; is_citizen: boolean; needs_trustees: boolean };

export type ListedParty = {
    id: string;
    party_type: PartyType;
    name: string;
    gender: 'female' | 'male' | null;
    nationality: string | null;
    national_id: string | null;
    registration_number: string | null;
    office_id: string;
    created_at: string;
    member_count: number;
    standing: Standing;
};

/** Whether the party's identity is proven, and anything that limits what it may hold. */
export function StandingBadges({ party }: { party: ListedParty }) {
    const { t } = useI18n();
    const isGroup = GROUP_TYPES.includes(party.party_type) && party.party_type !== 'association';

    return (
        <div className="flex flex-wrap gap-1">
            {!isGroup && (
                <Badge variant={party.standing.identity_proven ? 'secondary' : 'outline'}>
                    {t(party.standing.identity_proven ? 'party.proven' : 'party.unproven')}
                </Badge>
            )}
            {party.standing.needs_trustees && <Badge variant="destructive">{t('party.needs_trustees')}</Badge>}
            {!party.standing.is_citizen && (
                <Badge variant="outline" title={t('party.non_citizen_hint')}>
                    {t('party.non_citizen')}
                </Badge>
            )}
        </div>
    );
}
