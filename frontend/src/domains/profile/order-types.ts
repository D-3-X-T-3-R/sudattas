export type ShippingAddressRow = {
  shippingAddressId: string;
  userId?: string | null;
  isDefault?: boolean;
  recipientName?: string | null;
  phoneNumber?: string | null;
  country: string;
  stateRegion: string;
  city: string;
  postalCode: string;
  road?: string | null;
  apartmentNoOrName?: string | null;
};

export type AccountOrderRow = {
  orderId: string;
  userId: string;
  orderDate: string;
  cancelWindowEndsAt?: string | null;
  paymentMethod?: string | null;
  totalAmountPaise: string;
  totalAmountFormatted: string;
  statusId: string;
  statusName: string;
  invoiceId?: string | null;
  invoiceNumber?: string | null;
  invoiceGeneratedAt?: string | null;
  invoiceAvailable?: boolean | null;
  invoiceUrl?: string | null;
  cancelWindowHours?: number;
  returnWindowDays?: number;
};

export type AccountProfileRow = {
  userId: string;
  email: string;
  fullName?: string | null;
  address?: string | null;
  phone?: string | null;
  createDate: string;
  firstName?: string | null;
  lastName?: string | null;
  gender?: string | null;
  dateOfBirth?: string | null;
};

export type AccountOrderDetailRow = {
  orderDetailId: string;
  variantId: string;
  quantity: string;
  pricePaise: string;
  lineTotalMinor?: string;
  itemStatus?: string;
  cancelledAt?: string | null;
  priceFormatted: string;
  productDetails?: Array<{
    productId?: string;
    name?: string;
    formatted?: string;
    images?: Array<{
      url?: string | null;
      thumbnailUrl?: string | null;
      thumbnail_url?: string | null;
    }>;
    categoryDetails?: Array<{ categoryId?: string; name?: string; exchangeEligible?: boolean }>;
    /** Sibling sizes of this same product — the pool a customer can request an exchange into. */
    variantStock?: Array<{ variantId?: string; sizeId?: string; sizeName?: string; quantity?: number }>;
  }>;
};

export type AccountOrderDetailPayload = {
  order: AccountOrderRow & {
    orderDetails?: AccountOrderDetailRow[];
  };
  statusName: string;
  /** From Orders.refund_settlement_status (GraphQL). */
  refundSettlementStatus?: string | null;
  paymentIntents: Array<{
    intentId: string;
    amountPaise: string;
    currency?: string | null;
    status: string;
    razorpayPaymentId?: string | null;
    createdAt: string;
  }>;
  shipments: Array<{
    shipmentId: string;
    status: string;
    carrier?: string | null;
    awbCode?: string | null;
    createdAt: string;
    deliveredAt?: string | null;
    trackingEventsJson?: string | null;
    shiprocketStatusId?: string | null;
    shiprocketStatusLabel?: string | null;
  }>;
  events: Array<{
    eventId: string;
    eventType: string;
    fromStatus: string;
    toStatus: string;
    actorType: string;
    message: string;
    createdAt: string;
  }>;
  fulfillmentState: string;
  paymentState: string;
  /** Set while an online order waits for payment. `payableUntil` is null once the hold has ended. */
  awaitingPayment?: { payableUntil: string | null } | null;
  returnWindowDays: number;
  exchangeRequests: Array<{
    exchangeId: string;
    orderId: string;
    userId: string;
    orderDetailId: string;
    desiredVariantId: string;
    quantity: string;
    status: string;
    reason: string;
    createdAt: string;
    receivedAt?: string | null;
    replacementOrderId?: string | null;
  }>;
  returnRequests: Array<{
    returnId: string;
    orderId: string;
    userId: string;
    status: string;
    reason: string;
    createdAt: string;
    receivedAt?: string | null;
    refundAttemptId?: string | null;
    items: Array<{
      returnId: string;
      orderDetailId: string;
      quantity: string;
      refundAmountMinor: string;
      status: string;
    }>;
  }>;
  refundSummary?: {
    itemRefundMinor: number;
    shippingRefundMinor: number;
    totalRefundMinor: number;
    totalRefundFormatted: string;
    itemRefundFormatted: string;
    shippingRefundFormatted: string;
  };
};
