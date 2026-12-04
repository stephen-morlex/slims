import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

interface Device {
    id: string;
    office_id: string;
    kind: string;
    public_key: string;
    enrolled_at: string;
    revoked_at: string | null;
    revoked_after_sequence: number | null;
    revoked_reason: string | null;
    head_sequence: number | null;
    last_contact_at: string | null;
}

export default function Devices({ devices, officeId }: { devices: Device[]; officeId: string }) {
    return (
        <AppLayout title="Devices and relays">
            <EnrolForm officeId={officeId} />
            <table className="w-full text-left text-sm">
                <thead className="text-zinc-500">
                    <tr>
                        <th className="py-2">Device</th>
                        <th>Office</th>
                        <th>Last event</th>
                        <th>Status</th>
                    </tr>
                </thead>
                <tbody>
                    {devices.map((device) => (
                        <tr key={device.id} className="border-t border-zinc-200 align-top">
                            <td className="py-2">
                                <div className="font-medium">{device.id}</div>
                                <div className="text-zinc-500">{device.kind}</div>
                            </td>
                            <td className="py-2">{device.office_id}</td>
                            <td className="py-2">
                                {device.head_sequence
                                    ? `#${device.head_sequence} at ${device.last_contact_at}`
                                    : 'none yet'}
                            </td>
                            <td className="py-2">
                                {device.revoked_at ? (
                                    <span className="text-red-700">
                                        Revoked {device.revoked_at} after #{device.revoked_after_sequence} (
                                        {device.revoked_reason})
                                    </span>
                                ) : (
                                    <RevokeForm deviceId={device.id} />
                                )}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </AppLayout>
    );
}

function EnrolForm({ officeId }: { officeId: string }) {
    const { data, setData, post, processing, errors, reset } = useForm({
        device_id: '',
        office_id: officeId,
        kind: 'tablet',
        public_key: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/devices', { onSuccess: () => reset('device_id', 'public_key') });
    }

    return (
        <form onSubmit={submit} className="mb-6 flex flex-wrap items-start gap-2 text-sm">
            <div>
                <input
                    aria-label="Device ID"
                    placeholder="Device ID, e.g. terekeka-tab-07"
                    value={data.device_id}
                    onChange={(event) => setData('device_id', event.target.value)}
                    className="w-56 rounded border border-zinc-300 px-2 py-1"
                />
                <FieldError message={errors.device_id} />
            </div>
            <input
                aria-label="Office"
                value={data.office_id}
                onChange={(event) => setData('office_id', event.target.value)}
                className="w-40 rounded border border-zinc-300 px-2 py-1"
            />
            <select
                aria-label="Kind"
                value={data.kind}
                onChange={(event) => setData('kind', event.target.value)}
                className="rounded border border-zinc-300 px-2 py-1"
            >
                <option value="tablet">Tablet</option>
                <option value="relay">County relay</option>
            </select>
            <div>
                <input
                    aria-label="Public key"
                    placeholder="Public key (base64)"
                    value={data.public_key}
                    onChange={(event) => setData('public_key', event.target.value)}
                    className="w-80 rounded border border-zinc-300 px-2 py-1 font-mono text-xs"
                />
                <FieldError message={errors.public_key} />
            </div>
            <button type="submit" disabled={processing} className="rounded bg-zinc-900 px-3 py-1 text-white">
                Enrol
            </button>
        </form>
    );
}

function RevokeForm({ deviceId }: { deviceId: string }) {
    const { data, setData, post, processing, errors } = useForm({ reason: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/devices/${deviceId}/revocation`);
    }

    return (
        <form onSubmit={submit} className="flex flex-wrap gap-1">
            <input
                aria-label="Reason"
                placeholder="Reason, e.g. reported stolen"
                value={data.reason}
                onChange={(event) => setData('reason', event.target.value)}
                className="w-48 rounded border border-zinc-300 px-1"
            />
            <button type="submit" disabled={processing} className="rounded border border-red-700 px-2 text-red-700">
                Revoke
            </button>
            <FieldError message={errors.reason} />
        </form>
    );
}
