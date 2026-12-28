"use client";

import { createContext, useCallback, useContext, useMemo, useRef, useState } from "react";
import { usePathname } from "next/navigation";
import { CheckCircle2, AlertCircle, Info } from "lucide-react";

type ToastVariant = "default" | "success" | "error";

export type Toast = {
  id: number;
  title?: string;
  description: string;
  variant?: ToastVariant;
  group?: string;
};

type ToastInput = Omit<Toast, "id">;

type ToastContextValue = {
  toasts: Toast[];
  showToast: (toast: ToastInput) => void;
  dismissToast: (id: number) => void;
};

const ToastContext = createContext<ToastContextValue | null>(null);

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const isAdmin = pathname?.startsWith("/imtheboss") ?? false;
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextId = useRef(0);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const showToast = useCallback(
    (toast: ToastInput) => {
      const id = ++nextId.current;
      setToasts((prev) => {
        const next = toast.group
          ? prev.filter((t) => t.group !== toast.group)
          : prev;
        return [...next, { id, ...toast }];
      });
      window.setTimeout(() => dismissToast(id), isAdmin ? 8000 : 3000);
    },
    [dismissToast, isAdmin]
  );

  const value = useMemo(
    () => ({
      toasts,
      showToast,
      dismissToast,
    }),
    [toasts, showToast, dismissToast]
  );

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div
        aria-live="polite"
        aria-atomic="true"
        className={`pointer-events-none fixed inset-x-0 flex justify-end px-[clamp(1rem,2vw,1.5rem)] ${isAdmin ? "top-4 z-[100] sm:top-24" : "top-[calc(var(--site-header-h,6rem)+1rem)] z-[45]"}`}
      >
        <div className="flex w-full max-w-sm flex-col gap-3">
          {toasts.map((toast) => (
            <div key={toast.id} role={toast.variant === "error" ? "alert" : "status"}
              className={`toast-item pointer-events-auto ${isAdmin ? "admin-toast" : ""}`} data-variant={toast.variant ?? "default"}>
              <div className="toast-body">
                <div className="toast-icon" aria-hidden>
                  {toast.variant === "error" ? <AlertCircle size={20} /> : toast.variant === "success" ? <CheckCircle2 size={20} /> : <Info size={20} />}
                </div>
                <div className="toast-content">
                  {toast.title && <div className="toast-title">{toast.title}</div>}
                  <div className="toast-description">{toast.description}</div>
                </div>
                <button
                  type="button"
                  onClick={() => dismissToast(toast.id)}
                  className="toast-close"
                  aria-label="Dismiss notification"
                >
                  x
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </ToastContext.Provider>
  );
}

export function useToast() {
  const ctx = useContext(ToastContext);
  if (!ctx) {
    throw new Error("useToast must be used within ToastProvider");
  }
  return ctx;
}
