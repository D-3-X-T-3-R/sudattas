"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard } from "@/components/admin/admin-cards";
import {
  deleteEventLog,
  deleteUserActivity,
  fetchEventLogs,
  fetchUserActivities,
  type EventLogRow,
  type UserActivityRow,
} from "@/lib/admin-activity-log";
import { Button } from "@/components/ui/button";

function formatLogTime(raw: string): string {
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleString("en-IN", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function UserActivityTable({ rows, onDelete, isDeleting }: {
  rows: UserActivityRow[];
  onDelete: (id: string) => void;
  isDeleting: boolean;
}) {
  if (rows.length === 0) {
    return <p className="py-6 text-center text-sm text-[var(--color-muted)]">No activity recorded yet.</p>;
  }
  return (
    <div className="overflow-x-auto">
      <table className="admin-table w-full border-collapse text-sm md:min-w-[600px]">
        <caption className="sr-only">User activity log</caption>
        <thead>
          <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
            <th className="pb-2 pr-4 font-medium">When</th>
            <th className="pb-2 pr-4 font-medium">User</th>
            <th className="pb-2 pr-4 font-medium">Type</th>
            <th className="pb-2 pr-4 font-medium">Details</th>
            <th className="pb-2 font-medium sr-only">Actions</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.activityId} className="border-b border-[var(--color-line)] last:border-0">
              <td data-label="When" className="py-2.5 pr-4 text-[var(--color-muted)]">{formatLogTime(row.activityTime)}</td>
              <td data-label="User" className="py-2.5 pr-4 text-[var(--color-ink)]">#{row.userId}</td>
              <td data-label="Type" className="py-2.5 pr-4 text-[var(--color-ink)] capitalize">{row.activityType}</td>
              <td data-label="Details" className="py-2.5 pr-4 text-[var(--color-muted)]">{row.activityDetails}</td>
              <td data-actions className="py-2.5">
                <Button
                  type="button"
                  onClick={() => onDelete(row.activityId)}
                  disabled={isDeleting}
                  aria-label="Delete activity entry"
                  variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                >
                  <Trash2 className="h-4 w-4" />
                </Button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function EventLogTable({ rows, onDelete, isDeleting }: {
  rows: EventLogRow[];
  onDelete: (id: string) => void;
  isDeleting: boolean;
}) {
  if (rows.length === 0) {
    return <p className="py-6 text-center text-sm text-[var(--color-muted)]">No system events logged yet.</p>;
  }
  return (
    <div className="overflow-x-auto">
      <table className="admin-table w-full border-collapse text-sm md:min-w-[600px]">
        <caption className="sr-only">System event log</caption>
        <thead>
          <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
            <th className="pb-2 pr-4 font-medium">When</th>
            <th className="pb-2 pr-4 font-medium">User</th>
            <th className="pb-2 pr-4 font-medium">Event</th>
            <th className="pb-2 pr-4 font-medium">Description</th>
            <th className="pb-2 font-medium sr-only">Actions</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.logId} className="border-b border-[var(--color-line)] last:border-0">
              <td data-label="When" className="py-2.5 pr-4 text-[var(--color-muted)]">{formatLogTime(row.eventTime)}</td>
              <td data-label="User" className="py-2.5 pr-4 text-[var(--color-ink)]">#{row.userId}</td>
              <td data-label="Event" className="py-2.5 pr-4 text-[var(--color-ink)] capitalize">{row.eventType}</td>
              <td data-label="Description" className="py-2.5 pr-4 text-[var(--color-muted)]">{row.eventDescription}</td>
              <td data-actions className="py-2.5">
                <Button
                  type="button"
                  onClick={() => onDelete(row.logId)}
                  disabled={isDeleting}
                  aria-label="Delete event log entry"
                  variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                >
                  <Trash2 className="h-4 w-4" />
                </Button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function AdminActivityLogPage() {
  const queryClient = useQueryClient();
  const activitiesQuery = useQuery({ queryKey: ["admin", "user-activities"], queryFn: fetchUserActivities });
  const eventLogsQuery = useQuery({ queryKey: ["admin", "event-logs"], queryFn: fetchEventLogs });

  const deleteActivityMutation = useMutation({
    mutationFn: (activityId: string) => deleteUserActivity(activityId),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["admin", "user-activities"] }),
  });

  const deleteEventLogMutation = useMutation({
    mutationFn: (logId: string) => deleteEventLog(logId),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["admin", "event-logs"] }),
  });

  return (
    <AdminPageShell>
      <div className="space-y-5 lg:space-y-6">
        <AdminTableCard title="User activity">
          {activitiesQuery.isLoading ? (
            <RowsSkeleton label="Loading" />
          ) : null}
          {activitiesQuery.isError ? (
            <p data-error="true" className="py-6 text-center text-sm text-[var(--color-error)]">Could not load user activity.</p>
          ) : null}
          {!activitiesQuery.isLoading && !activitiesQuery.isError ? (
            <UserActivityTable
              rows={activitiesQuery.data ?? []}
              onDelete={(id) => deleteActivityMutation.mutate(id)}
              isDeleting={deleteActivityMutation.isPending}
            />
          ) : null}
        </AdminTableCard>

        <AdminTableCard title="System events">
          {eventLogsQuery.isLoading ? (
            <RowsSkeleton label="Loading" />
          ) : null}
          {eventLogsQuery.isError ? (
            <p data-error="true" className="py-6 text-center text-sm text-[var(--color-error)]">Could not load event log.</p>
          ) : null}
          {!eventLogsQuery.isLoading && !eventLogsQuery.isError ? (
            <EventLogTable
              rows={eventLogsQuery.data ?? []}
              onDelete={(id) => deleteEventLogMutation.mutate(id)}
              isDeleting={deleteEventLogMutation.isPending}
            />
          ) : null}
        </AdminTableCard>
      </div>
    </AdminPageShell>
  );
}
