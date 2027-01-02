"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminNumber } from "@/components/admin/admin-number";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Star, Trash2 } from "lucide-react";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTabButton, AdminTabStrip } from "@/components/admin/admin-tab-strip";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { StatusBadge } from "@/components/admin/status-badge";
import { DeleteEntityDialog } from "@/components/admin/delete-entity-dialog";
import {
  adminSetReviewStatus,
  deleteReviewAdmin,
  fetchReviewsAdmin,
  type AdminReviewRow,
} from "@/lib/admin-reviews";

const STATUS_TABS = [
  { value: "", label: "All" },
  { value: "pending", label: "Pending" },
  { value: "approved", label: "Approved" },
  { value: "rejected", label: "Rejected" },
] as const;

function formatReviewDate(raw: string): string {
  if (!raw) return "N/A";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString("en-IN", { day: "2-digit", month: "short", year: "numeric" });
}

export default function AdminReviewsPage() {
  const queryClient = useQueryClient();
  const [statusFilter, setStatusFilter] = useState("");
  const [deleteConfirm, setDeleteConfirm] = useState<AdminReviewRow | null>(null);
  const [deleteError, setDeleteError] = useState("");

  const reviewsQuery = useQuery({
    queryKey: ["admin", "reviews", statusFilter],
    queryFn: () => fetchReviewsAdmin(statusFilter || undefined),
  });

  const invalidate = () => queryClient.invalidateQueries({ queryKey: ["admin", "reviews"] });

  const statusMutation = useMutation({
    mutationFn: ({ reviewId, status }: { reviewId: string; status: "approved" | "rejected" }) =>
      adminSetReviewStatus(reviewId, status),
    onSuccess: () => invalidate(),
  });

  const deleteMutation = useMutation({
    mutationFn: (reviewId: string) => deleteReviewAdmin(reviewId),
    onSuccess: () => {
      invalidate();
      setDeleteConfirm(null);
      setDeleteError("");
    },
    onError: (err: Error) => setDeleteError(err.message || "Failed to delete review."),
  });

  const reviews = reviewsQuery.data ?? [];

  return (
    <AdminPageShell>
      <AdminTableCard
        title="Reviews"
        titleHidden
      >
        <AdminTabStrip activeId={statusFilter || "all"} role="group" aria-label="Review status" className="mb-4">
          {STATUS_TABS.map((tab) => (
            <AdminTabButton
              key={tab.value}
              tabId={tab.value || "all"}
              active={statusFilter === tab.value}
              onClick={() => setStatusFilter(tab.value)}
            >
              {tab.label}
            </AdminTabButton>
          ))}
        </AdminTabStrip>

        {reviewsQuery.isLoading ? (
          <RowsSkeleton label="Loading reviews" />
        ) : null}
        {reviewsQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load reviews.</p>
        ) : null}
        {!reviewsQuery.isLoading && !reviewsQuery.isError && reviews.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No reviews here.</p>
        ) : null}

        {!reviewsQuery.isLoading && !reviewsQuery.isError && reviews.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[720px]">
              <caption className="sr-only">Product reviews awaiting or under moderation</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Product</th>
                  <th className="pb-2 pr-4 font-medium">Customer</th>
                  <th className="pb-2 pr-4 font-medium">Rating</th>
                  <th className="pb-2 pr-4 font-medium">Comment</th>
                  <th className="pb-2 pr-4 font-medium">Status</th>
                  <th className="pb-2 pr-4 font-medium">Date</th>
                  <th className="pb-2 font-medium">Actions</th>
                </tr>
              </thead>
              <tbody>
                {reviews.map((r) => (
                  <tr key={r.reviewId} className="border-b border-[var(--color-line)] last:border-0">
                    <td data-label="Product" className="py-3 pr-4 text-[var(--color-ink)]">
                      #{r.productId}
                      {r.isVerifiedPurchase ? (
                        <span className="ml-2 rounded-full bg-[var(--color-green)]/10 px-2 py-0.5 text-xs font-medium text-[var(--color-green)]">
                          Verified purchase
                        </span>
                      ) : null}
                    </td>
                    <td data-label="Customer" className="py-3 pr-4 text-[var(--color-muted)]">#{r.userId}</td>
                    <td data-label="Rating" className="py-3 pr-4">
                      <span className="inline-flex items-center gap-1 text-[var(--color-ink)]">
                        <Star className="h-4 w-4 fill-[var(--color-gold)] text-[var(--color-gold)]" />
                        <AdminNumber value={r.rating} format={(value) => value.toFixed(1)} digitScale={10} finalText={String(r.rating)} />
                      </span>
                    </td>
                    <td data-label="Comment" className="max-w-[16rem] py-3 pr-4 text-[var(--color-muted)]">
                      {r.comment ? r.comment : <span className="italic">No comment</span>}
                    </td>
                    <td data-label="Status" className="py-3 pr-4">
                      <StatusBadge label={r.reviewStatus} />
                    </td>
                    <td data-label="Date" className="py-3 pr-4 text-[var(--color-muted)]">{formatReviewDate(r.createdAt)}</td>
                    <td data-actions className="py-3">
                      <div className="flex flex-wrap gap-1.5">
                        {r.reviewStatus !== "approved" && (
                          <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            disabled={statusMutation.isPending}
                            onClick={() => statusMutation.mutate({ reviewId: r.reviewId, status: "approved" })}
                          >
                            Approve
                          </Button>
                        )}
                        {r.reviewStatus !== "rejected" && (
                          <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            disabled={statusMutation.isPending}
                            onClick={() => statusMutation.mutate({ reviewId: r.reviewId, status: "rejected" })}
                          >
                            Reject
                          </Button>
                        )}
                        <Button
                          type="button"
                          onClick={() => {
                            setDeleteError("");
                            setDeleteConfirm(r);
                          }}
                          aria-label={`Delete review ${r.reviewId}`}
                          variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
      </AdminTableCard>

      <DeleteEntityDialog
        entity={deleteConfirm ? { name: `review #${deleteConfirm.reviewId}` } : null}
        label="review"
        isPending={deleteMutation.isPending}
        error={deleteError}
        onClose={() => {
          setDeleteConfirm(null);
          setDeleteError("");
        }}
        onConfirm={() => {
          if (deleteConfirm) deleteMutation.mutate(deleteConfirm.reviewId);
        }}
      />
    </AdminPageShell>
  );
}
