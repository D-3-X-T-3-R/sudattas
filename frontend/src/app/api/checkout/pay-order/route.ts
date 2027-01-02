import {
  apiError,
  callGraphqlAsCustomer,
  graphqlErrorToApiStatus,
  requireAuthenticatedCustomerUserId,
} from "@/lib/server-session-auth";
import { statusNameFromId } from "@/lib/order-state";
import {
  pickCheckoutPaymentIntent,
  resolveUnpaidOrder,
  type CheckoutPaymentIntentRow,
  type UnpaidOrderState,
} from "@/lib/unpaid-order";

type OrderRow = { orderId: string; userId?: string; statusId: string; paymentMethod?: string | null };

const ORDER_QUERY = `query UnpaidOrder($search: SearchOrder!) {
  searchOrder(search: $search) {
    orderId
    userId
    statusId
    paymentMethod
  }
}`;

const STATUS_LOOKUP_QUERY = `query UnpaidOrderStatuses {
  searchOrderStatus {
    statusId
    statusName
  }
}`;

const PAYMENT_QUERY = `query UnpaidOrderPayment($input: GetPaymentIntent!) {
  getPaymentIntent(input: $input) {
    intentId
    razorpayOrderId
    razorpayKeyId
    orderId
    amountPaise
    currency
    status
    expiresAt
  }
}`;

const REFUSAL: Record<Exclude<UnpaidOrderState, "payable">, string> = {
  confirming: "We're already confirming a payment for this order. Please don't pay again.",
  needs_review: "Your payment for this order is being checked by our team. Please don't pay again.",
  paid: "This order is already paid.",
  released: "The hold on this order has ended, so it can't be paid any more.",
  unavailable: "This order can't be paid online.",
};

function ok(data: unknown) {
  return Response.json({ ok: true, data, errorCode: null, message: null, fieldErrors: null, retryable: false });
}

async function loadUnpaidOrder(orderId: string) {
  if (!orderId) return { error: apiError("Order ID is required", 400, "VALIDATION_ERROR") };
  const userId = await requireAuthenticatedCustomerUserId();
  if (!userId) return { error: apiError("Please sign in to see this order.", 401, "UNAUTHORIZED") };

  const [orders, statuses, payments] = await Promise.all([
    callGraphqlAsCustomer<{ searchOrder?: OrderRow[] }>(userId, ORDER_QUERY, {
      search: { userId, orderId, limit: "1", offset: "0" },
    }),
    callGraphqlAsCustomer<{ searchOrderStatus?: Array<{ statusId: string; statusName: string }> }>(
      userId,
      STATUS_LOOKUP_QUERY
    ),
    callGraphqlAsCustomer<{ getPaymentIntent?: CheckoutPaymentIntentRow[] }>(userId, PAYMENT_QUERY, {
      input: { orderId },
    }),
  ]);
  const errors = [orders, statuses, payments].find((result) => result.errors?.length)?.errors;
  if (errors?.length) {
    const { status, message } = graphqlErrorToApiStatus(errors, "Could not load this order");
    return { error: apiError(message, status, "GRAPHQL_ERROR") };
  }
  const order = orders.data?.searchOrder?.[0];
  if (!order || order.orderId !== orderId || (order.userId && order.userId !== userId)) {
    return { error: apiError("Order not found", 404, "NOT_FOUND") };
  }
  const statusNameById = new Map(
    (statuses.data?.searchOrderStatus ?? []).map((row) => [row.statusId, row.statusName])
  );
  const intents = payments.data?.getPaymentIntent ?? [];
  const unpaid = resolveUnpaidOrder(
    { statusName: statusNameFromId(order.statusId, statusNameById), paymentMethod: order.paymentMethod },
    intents
  );
  return { order, unpaid, intent: pickCheckoutPaymentIntent(orderId, intents) };
}

/** Can this order still be paid, and for how long is its stock held? */
export async function GET(request: Request) {
  const orderId = new URL(request.url).searchParams.get("orderId")?.trim() ?? "";
  const loaded = await loadUnpaidOrder(orderId);
  if (loaded.error) return loaded.error;
  return ok({ orderId, ...loaded.unpaid });
}

/** Reopens payment for the same order. Never creates a second order or payment. */
export async function POST(request: Request) {
  const body = (await request.json().catch(() => ({}))) as { orderId?: unknown };
  const loaded = await loadUnpaidOrder(String(body.orderId ?? "").trim());
  if (loaded.error) return loaded.error;
  const { order, unpaid, intent } = loaded;
  if (unpaid.state !== "payable") {
    return apiError(REFUSAL[unpaid.state], 409, "ORDER_NOT_PAYABLE");
  }
  if (!intent?.razorpayKeyId) {
    return apiError("The payment service is not available right now.", 502, "PAYMENT_PROVIDER_ERROR");
  }
  return ok({
    order: { orderId: order.orderId },
    paymentIntent: {
      ...intent,
      razorpayOrderId: intent.razorpayOrderId.trim(),
      currency: intent.currency ?? "INR",
    },
    holdSecondsLeft: unpaid.secondsLeft,
    idempotency: { verifyKey: `checkout-verify-${crypto.randomUUID()}` },
  });
}
