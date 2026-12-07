import { Badge } from '@/components/ui/badge';
import { useI18n } from '@/lib/i18n';

export type Plan = {
    id: string;
    name: string;
    jurisdiction_path: string;
    status: 'proposed' | 'adopted' | 'rejected';
    effective_from: string;
    gazette_ref: string;
    decision_id: string | null;
    zone_count: number;
    in_force: boolean;
};

export function StatusBadge({ plan }: { plan: Plan }) {
    const { t } = useI18n();

    if (plan.in_force) {
        return <Badge>{t('zoning.in_force')}</Badge>;
    }
    return (
        <Badge variant={plan.status === 'rejected' ? 'destructive' : 'outline'}>
            {t(`zoning.statuses.${plan.status}`)}
        </Badge>
    );
}
