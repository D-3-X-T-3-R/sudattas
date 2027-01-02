# Shiprocket API — Order and Shipment Status Codes & Integration Reference

**Verified:** 1 January 2027  
**Scope:** Shiprocket API v1, tracking API and tracking webhook.  
**Primary sources:** [Orders API reference — Filters → status](https://apidocs.shiprocket.in/api/v1/#tag/orders), [Tracking status guide](https://apidocs.shiprocket.in/guides/tracking-statuses/), and [Webhook guide — Status codes](https://apidocs.shiprocket.in/guides/webhooks/#status-codes).

**Revision:** Expanded after inspecting the rendered, interactive Orders reference directly; the order table was not visible in the indexed operation pages.

This reference reconciles the official documentation consulted on 1 January 2027:

- **75 shipment IDs** in the dedicated tracking-status guide, plus **3 additional shipment IDs** (43, 68 and 75) in the official webhook status table: **78 distinct documented shipment IDs** across both sources.
- **82 order IDs** listed in the rendered Orders API reference (range 1–90, with gaps).
- Two independent namespaces: the webhook's `current_status_id` is an order ID, while `shipment_status_id` is a shipment ID.
- Terminality is documented for the 75 dedicated tracking-guide statuses only. The supplemental webhook codes are preserved with an unverified terminal classification, not silently treated as final.
- Status names are factual API identifiers. Meanings in this document are concise explanatory summaries; where the source merely names a status, the explanation is an interpretation of that name and is explicitly qualified when ambiguous.

The [official tracking guide](https://apidocs.shiprocket.in/guides/tracking-statuses/) is the primary reference for tracking behaviour; the [official webhook guide](https://apidocs.shiprocket.in/guides/webhooks/#status-codes) and [Orders table](https://apidocs.shiprocket.in/api/v1/#tag/orders) supplement it. The sources do not fully agree, so this document distinguishes their scope instead of inventing missing transitions.

## 1. Complete shipment status reference — 75 tracking-guide IDs + 3 supplemental IDs

- **Status:** canonical label used by the webhook and normalized scan records.
- **Tracking label:** value documented for `tracking_data.shipment_track[].current_status`. The em dash indicates an empty string.
- **Direction:** Forward = outbound; Return = RTO or reverse shipment; Both = either.
- **Final:** the current official guide's terminal/end-state classification for the shipment, not an instruction to refund, close the business order, or ignore legitimate later corrections.

| ID | Canonical status | Tracking API label | Meaning | Direction | Final |
| ---: | --- | --- | --- | --- | --- |
| 1 | `AWB ASSIGNED` | `AWB Assigned` | Carrier tracking number allocated. | Both | No |
| 2 | `LABEL GENERATED` | `Label Generated` | Shipping label created. | Forward | No |
| 3 | `PICKUP GENERATED` | `Pickup Generated` | Courier collection requested. | Both | No |
| 4 | `PICKUP QUEUED` | `Pickup Queued` | Collection request awaiting processing. | Both | No |
| 5 | `MANIFEST GENERATED` | `Manifest Generated` | Manifest produced. | Forward | No |
| 6 | `SHIPPED` | `Shipped` | Courier dispatched parcel. | Both | No |
| 7 | `DELIVERED` | `Delivered` | Confirmed delivery to the relevant recipient. | Both | Yes |
| 8 | `CANCELLED` | `Canceled` | Shipment cancellation completed. | Both | Yes |
| 9 | `RTO INITIATED` | `RTO Initiated` | Undelivered forward parcel entering RTO. | Return | No |
| 10 | `RTO DELIVERED` | `RTO Delivered` | RTO parcel received back by seller. | Return | Yes |
| 11 | `PENDING` | `Pending` | Meaning not further specified in the guide. | Forward | No |
| 12 | `LOST` | `Lost` | Parcel reported lost. | Forward | Yes |
| 13 | `PICKUP ERROR` | `Pickup Error` | Courier collection request failed. | Both | No |
| 14 | `RTO ACKNOWLEDGED` | `RTO Acknowledged` | Seller confirmed receipt of RTO parcel. | Return | Yes |
| 15 | `PICKUP RESCHEDULED` | `Pickup Rescheduled` | Collection moved to another schedule. | Both | No |
| 16 | `CANCELLATION REQUESTED` | `Cancellation Requested` | Cancellation submitted following pickup scheduling. | Forward | No |
| 17 | `OUT FOR DELIVERY` | `Out for Delivery` | Courier taking parcel to recipient. | Both | No |
| 18 | `IN TRANSIT` | `In Transit` | Parcel moving through network. | Both | No |
| 19 | `OUT FOR PICKUP` | `Out for Pickup` | Courier heading to collection point. | Both | No |
| 20 | `PICKUP EXCEPTION` | `Pickup Exception` | Collection attempt unsuccessful. | Both | No |
| 21 | `UNDELIVERED` | `Undelivered` | Delivery attempt unsuccessful; NDR case. | Both | No |
| 22 | `DELAYED` | `Delivery Delayed` | Courier reports delivery running late. | Forward | No |
| 23 | `PARTIAL DELIVERED` | — | Delivery completed for only some of shipment. | Forward | Yes |
| 24 | `DESTROYED` | `DESTROYED` | Parcel destroyed. | Forward | Yes |
| 25 | `DAMAGED` | `DAMAGED` | Parcel damaged. | Forward | Yes |
| 26 | `FULFILLED` | `FULFILLED` | International fulfilment recorded. | Forward | Yes |
| 27 | `PICKUP BOOKED` | `Pickup Booked` | Collection reserved for a future date. | Forward | No |
| 38 | `REACHED AT DESTINATION HUB` | `REACHED AT DESTINATION HUB` | Parcel at destination sorting facility. | Forward | No |
| 39 | `MISROUTED` | `MISROUTED` | Parcel routed incorrectly. | Forward | No |
| 40 | `RTO NDR` | `RTO_NDR` | Return-leg delivery attempt unsuccessful. | Return | No |
| 41 | `RTO OFD` | `RTO_OFD` | Return parcel on last-mile journey to seller. | Return | No |
| 42 | `PICKED UP` | `PICKED UP` | Courier has taken possession. | Both | No |
| 44 | `DISPOSED OFF` | `DISPOSED OFF` | Parcel disposed of by carrier. | Both | Yes |
| 45 | `CANCELLED BEFORE DISPATCH` | — | Cancelled ahead of dispatch. | Forward | No |
| 46 | `RTO IN TRANSIT` | `RTO IN INTRANSIT` | Return parcel moving toward seller. | Return | No |
| 47 | `QC FAILED` | `QC FAILED` | Reverse pickup item did not pass inspection. | Return | No |
| 48 | `REACHED WAREHOUSE` | `Reached Warehouse` | International parcel arrived at warehouse. | Forward | No |
| 49 | `CUSTOM CLEARED` | `Custom Cleared` | International customs clearance obtained. | Forward | No |
| 50 | `IN FLIGHT` | `In Flight` | International parcel travelling by air. | Forward | No |
| 51 | `HANDOVER TO COURIER` | — | International parcel transferred to carrier. | Forward | No |
| 52 | `SHIPMENT BOOKED` | `Shipment Booked` | Carrier shipment reservation recorded. | Forward | No |
| 54 | `IN TRANSIT OVERSEAS` | `In Transit Overseas` | International parcel travelling abroad. | Forward | No |
| 55 | `CONNECTION ALIGNED` | `Connection Aligned` | Meaning not further specified in the guide. | Forward | No |
| 56 | `REACHED OVERSEAS WAREHOUSE` | `Reached Overseas Warehouse` | International parcel arrived at foreign warehouse. | Forward | No |
| 57 | `CUSTOM CLEARED OVERSEAS` | `Custom Cleared Overseas` | Destination-country customs clearance obtained. | Forward | No |
| 59 | `BOX PACKING` | `Box Packing` | Fulfilment-centre parcel being boxed. | Forward | No |
| 60 | `FC ALLOCATED` | `FC Allocated` | Order assigned to a fulfilment facility. | Forward | No |
| 61 | `PICKLIST GENERATED` | `Picklist Generated` | Fulfilment picking list created. | Forward | No |
| 62 | `READY TO PACK` | `Ready To Pack` | Items picked; packing may begin. | Forward | No |
| 63 | `PACKED` | `Packed` | Fulfilment packing completed. | Forward | No |
| 67 | `FC MANIFEST GENERATED` | `FC MANIFEST GENERATED` | Fulfilment facility produced manifest. | Forward | No |
| 71 | `HANDOVER EXCEPTION` | `HANDOVER EXCEPTION` | Problem transferring parcel from facility to carrier. | Forward | No |
| 72 | `PACKED EXCEPTION` | `PACKED EXCEPTION` | Problem during fulfilment packing. | Forward | No |
| 73 | `ON HOLD` | `ON HOLD` | Meaning not further specified in the guide. | Forward | No |
| 74 | `RTO REQUESTED` | `RTO REQUESTED` | RTO requested but not necessarily underway. | Return | No |
| 76 | `UNTRACEABLE` | `UNTRACEABLE` | Carrier currently unable to locate parcel. | Both | No |
| 77 | `ISSUE RELATED TO THE RECIPIENT` | `Issue Related To The Receipent` | Recipient-side problem is blocking delivery. | Forward | No |
| 78 | `REACHED BACK AT SELLER CITY` | `Reached Back At The Seller City` | Return parcel at seller's city. | Return | No |
| 79 | `RIDER ASSIGNED` | `Rider Assigned` | Hyperlocal rider allocated instead of AWB-assigned event. | Forward | No |
| 80 | `RIDER UNASSIGNED` | `Rider Unassigned` | Hyperlocal rider removed; replacement sought. | Forward | No |
| 81 | `RIDER REACHED AT PICKUP` | `Rider Reached Pickup` | Hyperlocal rider arrived to collect. | Forward | No |
| 82 | `RIDER REACHED AT DROP` | `Rider Reached Drop` | Hyperlocal rider arrived at destination. | Forward | No |
| 83 | `SEARCHING FOR RIDER` | `Searching For Rider` | Hyperlocal rider allocation in progress. | Forward | No |
| 84 | `REACHED CUSTOM OVERSEAS` | `REACHED CUSTOM OVERSEAS` | International parcel arrived at destination customs. | Forward | No |
| 85 | `ON HOLD CUSTOM OVERSEAS` | `ON HOLD CUSTOM OVERSEAS` | Destination-country customs hold. | Forward | No |
| 86 | `PROCESSING IN CUSTOMS OVERSEAS` | `PROCESSING IN CUSTOMS OVERSEAS` | Destination-country customs processing underway. | Forward | No |
| 87 | `DESTROYED OVERSEAS` | `DESTROYED OVERSEAS` | Parcel destroyed abroad. | Forward | Yes |
| 88 | `RIDER SCHEDULED` | `Rider Scheduled` | Future hyperlocal rider pickup arranged. | Forward | No |
| 89 | `RIDER REASSIGNED` | `Rider ReAssigned` | Hyperlocal rider allocation changed. | Forward | No |
| 90 | `EN ROUTE TO THE DESTINATION` | `EN ROUTE TO THE DESTINATION` | International parcel travelling toward destination. | Forward | No |
| 91 | `RETURNED TO WAREHOUSE` | `RETURNED TO WAREHOUSE` | Meaning not further specified in the guide. | Return | No |
| 93 | `WAREHOUSE LOST` | — | Parcel missing within fulfilment facility. | Forward | No |
| 94 | `COLLECTION BOOKED` | `COLLECTION BOOKED` | Meaning not further specified in the guide. | Forward | No |
| 95 | `OUT FOR COLLECTION` | `OUT FOR COLLECTION` | Meaning not further specified in the guide. | Forward | No |
| 96 | `COLLECTION COMPLETE` | `COLLECTION COMPLETE` | Detailed meaning unspecified; forward workflow treats it as delivered. | Forward | Yes |

**IDs absent from the dedicated tracking guide (within 1–96):** 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 43, 53, 58, 64, 65, 66, 68, 69, 70, 75, 92. Three of these — 43, 68 and 75 — are nevertheless listed in the webhook documentation (see below). The other 18 are not verified shipment IDs in either current guide.

### Additional official webhook shipment codes

The [webhook status-code table](https://apidocs.shiprocket.in/guides/webhooks/#status-codes) contains three codes not present in the dedicated tracking-status guide. All three are also in the status table under [Tracking](https://apidocs.shiprocket.in/api/v1/#tag/tracking) in the API reference, and 43 is in its [Shipments](https://apidocs.shiprocket.in/api/v1/#tag/shipments) table. The [official Postman Shipments collection](https://www.postman.com/shiprocketdev/shiprocket-dev-s-public-workspace/documentation/qu05zax/shiprocket-api?entity=request-8407119-80d9bf7d-4132-4a1b-8834-0a40d27f58a5) also lists 43. These are documented identifiers, not invented or unknown IDs.

| Shipment ID | Official webhook table name | Meaning / interpretation | Tracking API label | Direction | Final |
| ---: | --- | --- | --- | --- | --- |
| 43 | Self Fulfilled | Seller-managed fulfilment; detailed tracking semantics not specified. | Unverified | Unverified | Unverified |
| 68 | Processed At Warehouse | Warehouse processing recorded; exact operational transition unspecified. | Unverified | Unverified | Unverified |
| 75 | RTO Lock | RTO lock state; conditions and effects not specified. | Unverified | Unverified | Unverified |

The older Postman code list is not a replacement for the current guide. Preserve all three raw IDs and labels; operationally default to non-final and reconcile if needed. This is a defensive application policy, **not** an official assertion that the three states are non-terminal.

**IDs not documented by either current shipment table within 1–96:** 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 53, 58, 64, 65, 66, 69, 70, 92. Numeric gaps are intentional from the point of view of the documented enum: do not fill them from the order enum.

## 2. Official final shipment statuses

The 12 final statuses explicitly marked in the dedicated tracking guide are:

- **7** — DELIVERED
- **8** — CANCELLED
- **10** — RTO DELIVERED
- **12** — LOST
- **14** — RTO ACKNOWLEDGED
- **23** — PARTIAL DELIVERED
- **24** — DESTROYED
- **25** — DAMAGED
- **26** — FULFILLED
- **44** — DISPOSED OFF
- **87** — DESTROYED OVERSEAS
- **96** — COLLECTION COMPLETE

Important edge cases:

- 45 (cancelled before dispatch) is not classified as final in the current tracking guide despite its name.
- 93 (warehouse lost) and 76 (untraceable) are not classified as final; 12 (lost) is final.
- 21 (undelivered) is not final: an NDR may be resolved with another attempt, or the shipment may enter RTO.
- 9 (RTO initiated) is not final; 10 (RTO delivered) and 14 (RTO acknowledged) are final.
- 23 (partial delivered) is a terminal shipment status, but is not equivalent to a fully fulfilled customer order.
- 7 on a reverse shipment confirms delivery on that shipment's leg, not necessarily delivery to the original customer.
- Treat any unrecognized numeric ID, or supplemental code 43, 68 or 75 without a verified final classification, as non-final by default and retain its raw label. This is a conservative application policy.


## 3. Order status and shipment status are different enums

Never use the table in Section 1 to decode order status IDs, API success flags, HTTP status codes, or courier-specific scan codes.

| Source | Field | Interpretation |
| --- | --- | --- |
| Tracking webhook | `shipment_status_id` | Shipment ID from Section 1 (including supplemental documented webhook IDs); integer. |
| Tracking webhook | `shipment_status` | Canonical shipment label. |
| Tracking webhook | `current_status_id` | Order-level status ID, separate mapping. |
| Tracking webhook | `current_status` | Order-level status label. |
| Tracking API | `tracking_data.shipment_status` | Shipment status ID; may be numeric, numeric text or empty depending on endpoint/response. |
| Tracking API | `tracking_data.shipment_track[].current_status` | Shipment-level display label, not the webhook order label. |
| Tracking API | `tracking_data.shipment_track[].current_status_id` | Shipment-level current code when provided. Prefer the primary `shipment_status` field. |
| Tracking API | `tracking_data.shipment_track_activities[].sr-status` | Normalized shipment code for an individual scan; may be `NA`. |
| Tracking API | `tracking_data.shipment_track_activities[].sr-status-label` | Normalized label for scan. |
| Tracking webhook | `scans[].sr-status`, `scans[].sr-status-label` | Normalized scan code and label. |
| Scan data | `status` | Carrier-defined code, not a Shiprocket enum. |
| Orders API | `data[].status_code`, `data[].status` | Order-level numeric code and label. |
| Tracking API | `tracking_data.track_status` | Lookup result flag: 1 = tracking available; 0 = tracking unavailable or unsuccessful. Not a shipment status. |

Example demonstrating the collision (illustrative payload, fictitious identifiers):

```json
{
  "awb": "EXAMPLE-AWB-001",
  "order_id": "STORE-1001",
  "current_status": "RTO INITIATED",
  "current_status_id": 15,
  "shipment_status": "RTO INITIATED",
  "shipment_status_id": 9,
  "is_return": 0
}
```

Order code 15 means RTO initiated; shipment code 15 means pickup rescheduled. The correct shipment code for this event is 9.

### Complete published order-status enumeration (82 IDs)

Source: [Official interactive Orders API reference](https://apidocs.shiprocket.in/api/v1/#tag/orders) → **Filters → status**. The [webhook guide](https://apidocs.shiprocket.in/guides/webhooks/#status-codes) explicitly points to this table for `current_status_id`. It also supplies numeric values for `GET /orders?filter_by=status&filter=...`.

The official table provides names; the meaning column below is a concise interpretation of those names. It does not publish a separate order-terminal classification, so the shipment terminal set must not be applied to order codes.

| Order ID | Published status name | Meaning / interpretation |
| ---: | --- | --- |
| 1 | `New` | New order recorded. |
| 2 | `Invoiced` | Order invoice generated. |
| 3 | `Ready To Ship` | Order prepared for shipping. |
| 4 | `Pickup Scheduled` | Collection scheduled. |
| 5 | `Canceled` | Order cancellation recorded. |
| 6 | `Shipped` | Order dispatched. |
| 7 | `Delivered` | Order delivery recorded. |
| 8 | `ePayment Failed` | Electronic payment failed. |
| 9 | `Returned` | Order marked returned; detailed reason not specified. |
| 10 | `Unmapped` | Order not mapped; precise conditions unspecified. |
| 11 | `Unfulfillable` | Order cannot be fulfilled. |
| 12 | `Pickup Queue` | Collection request queued. |
| 13 | `Pickup Rescheduled` | Collection moved to another schedule. |
| 14 | `Pickup Error` | Collection scheduling produced an error. |
| 15 | `RTO Initiated` | Return to origin initiated. |
| 16 | `RTO Delivered` | Return parcel delivered to seller. |
| 17 | `RTO Acknowledged` | Return receipt acknowledged. |
| 18 | `Cancellation Requested` | Cancellation submitted, not necessarily final. |
| 19 | `Out for Delivery` | Delivery attempt underway. |
| 20 | `In Transit` | Parcel travelling through carrier network. |
| 21 | `Return Pending` | Customer return awaiting processing. |
| 22 | `Return Initiated` | Reverse return workflow started. |
| 23 | `Return Pickup Queued` | Reverse collection request queued. |
| 24 | `Return Pickup Error` | Reverse collection scheduling failed. |
| 25 | `Return In Transit` | Reverse parcel travelling. |
| 26 | `Return Delivered` | Reverse parcel delivered to return destination. |
| 27 | `Return Cancelled` | Reverse order cancellation recorded. |
| 28 | `Return Pickup Generated` | Reverse collection requested. |
| 29 | `Return Cancellation Requested` | Cancellation of return order submitted. |
| 30 | `Return Pickup Cancelled` | Reverse collection cancelled. |
| 31 | `Return Pickup Rescheduled` | Reverse collection moved to a new schedule. |
| 32 | `Return Picked Up` | Reverse item collected by carrier. |
| 33 | `Lost` | Parcel reported lost. |
| 34 | `Out For Pickup` | Courier heading to collection point. |
| 35 | `Pickup Exception` | Collection attempt encountered an issue. |
| 36 | `Undelivered` | Delivery attempt unsuccessful. |
| 37 | `Delivery Delayed` | Delivery running late. |
| 38 | `Partial Delivered` | Only part of the order delivered. |
| 39 | `Destroyed` | Parcel reported destroyed. |
| 40 | `Damaged` | Parcel reported damaged. |
| 41 | `Fulfilled` | Order marked fulfilled; scope depends on workflow. |
| 42 | `Archived` | Order archived. |
| 43 | `Reached Destination Hub` | Parcel arrived at destination facility. |
| 44 | `Misrouted` | Parcel routed incorrectly. |
| 45 | `RTO_OFD` | Return-to-origin parcel out for delivery to seller. |
| 46 | `RTO_NDR` | Delivery attempt on RTO leg unsuccessful. |
| 47 | `Return Out For Pickup` | Courier heading to collect a reverse parcel. |
| 48 | `Return Out For Delivery` | Reverse parcel out for delivery to return destination. |
| 49 | `Return Pickup Exception` | Reverse collection attempt encountered an issue. |
| 50 | `Return Undelivered` | Reverse delivery attempt unsuccessful. |
| 51 | `Picked Up` | Parcel collected by carrier. |
| 52 | `Self Fulfilled` | Seller-managed fulfilment; detailed semantics unspecified. |
| 53 | `Disposed Off` | Parcel disposed of. |
| 54 | `Canceled before Dispatched` | Order cancellation recorded ahead of dispatch. |
| 55 | `RTO In-Transit` | Return parcel moving toward seller. |
| 57 | `QC Failed` | Quality check unsuccessful. |
| 58 | `Reached Warehouse` | Parcel arrived at warehouse. |
| 59 | `Custom Cleared` | Customs clearance obtained. |
| 60 | `In Flight` | International parcel travelling by air. |
| 61 | `Handover to Courier` | Parcel transferred to courier. |
| 62 | `Booked` | Shipment booking recorded. |
| 64 | `In Transit Overseas` | Parcel moving abroad. |
| 65 | `Connection Aligned` | Exact operational meaning unspecified. |
| 66 | `Reached Overseas Warehouse` | Parcel arrived at an overseas warehouse. |
| 67 | `Custom Cleared Overseas` | Foreign customs clearance obtained. |
| 68 | `RETURN ACKNOWLEGED` | Return acknowledgement recorded; spelling follows reference. |
| 69 | `Box Packing` | Order undergoing boxing. |
| 70 | `Pickup Booked` | Collection reserved. |
| 71 | `DARKSTORE SCHEDULED` | Darkstore scheduling recorded; exact transition unspecified. |
| 72 | `Allocation in Progress` | Order allocation underway. |
| 73 | `FC Allocated` | Fulfilment centre assigned. |
| 74 | `Picklist Generated` | Fulfilment picking list created. |
| 75 | `Ready to Pack` | Order prepared for packing. |
| 76 | `Packed` | Packing completed. |
| 80 | `FC MANIFEST GENERATED` | Fulfilment centre manifest created. |
| 81 | `PROCESSED AT WAREHOUSE` | Warehouse processing recorded; exact transition unspecified. |
| 82 | `PACKED EXCEPTION` | Packing issue recorded. |
| 83 | `HANDOVER EXCEPTION` | Carrier handover issue recorded. |
| 87 | `RTO_LOCK` | RTO lock state; exact conditions and effects unspecified. |
| 88 | `UNTRACEABLE` | Carrier unable to locate parcel. |
| 89 | `ISSUE_RELATED_TO_THE_RECIPIENT` | Recipient-side issue prevents normal delivery. |
| 90 | `REACHED_BACK_AT_SELLER_CITY` | Returning parcel reached seller's city. |

**Unlisted order IDs (within 1–90):** 56, 63, 77, 78, 79, 84, 85, 86. Do not derive their meanings from shipment codes. New codes may be added.

### Corresponding order and shipment status IDs

These are matching named statuses across the two dictionaries, **not** a guarantee that every event sends both values simultaneously. The actual order code depends on the entire order and whether the shipment is forward, a reverse return, or RTO.

| Status / event | Order ID (`current_status_id`) | Shipment ID (`shipment_status_id`) |
| --- | ---: | ---: |
| Pickup Rescheduled | 13 | 15 |
| Cancellation Requested | 18 | 16 |
| Cancelled | 5 | 8 |
| Picked Up | 51 | 42 |
| Delivered | 7 | 7 |
| RTO Initiated | 15 | 9 |
| RTO Delivered | 16 | 10 |
| RTO Acknowledged | 17 | 14 |
| Cancelled Before Dispatch | 54 | 45 |
| Partial Delivered | 38 | 23 |
| Reached Destination Hub | 43 | 38 |
| RTO Out for Delivery | 45 | 41 |
| RTO In Transit | 55 | 46 |
| Reached Overseas Warehouse | 66 | 56 |
| In Transit | 20 | 18 |
| Pickup Error | 14 | 13 |
| Pickup Exception | 35 | 20 |
| Out for Pickup | 34 | 19 |
| Out for Delivery | 19 | 17 |
| Undelivered | 36 | 21 |
| Self Fulfilled | 52 | 43 |
| Processed At Warehouse | 81 | 68 |
| RTO Lock | 87 | 75 |

**Collisions to test:** order 1 = New vs shipment 1 = AWB Assigned; order 5 = Canceled vs shipment 5 = Manifest Generated; order 15 = RTO Initiated vs shipment 15 = Pickup Rescheduled; order 42 = Archived vs shipment 42 = Picked Up. Order status codes 21–32 and 47–50 describe reverse-order workflows that do not have a universal one-to-one shipment status mapping.

Always store both raw IDs and labels independently. Only decode them through their own dictionary. Use the shipment's own direction and actual order data to determine business-level transitions.

## 4. Tracking, order lookup, creation and AWB operations

API base: `https://apiv2.shiprocket.in/v1/external`.

Authenticate API requests with `Authorization: Bearer <token>`, obtained via `POST /auth/login`. This is distinct from the security token configured for inbound webhooks.

| Method | Relative path | Reference |
| --- | --- | --- |
| GET | `/courier/track/awb/{awb_code}` | [Track by AWB](https://apidocs.shiprocket.in/api/v1/ops/trackAwb/) |
| POST | `/courier/track/awbs` | [Track multiple AWBs](https://apidocs.shiprocket.in/api/v1/ops/trackAwbs/) |
| GET | `/courier/track/shipment/{shipment_id}` | [Track by shipment ID](https://apidocs.shiprocket.in/api/v1/ops/trackShipment/) |
| GET | `/courier/track?order_id={order_id}&channel_id={channel_id}` | [Track by channel order ID](https://apidocs.shiprocket.in/api/v1/ops/trackOrder/) |
| GET | `/orders/show/{id}` | [Get specific Shiprocket order](https://apidocs.shiprocket.in/api/v1/ops/getOrder/) |
| GET | `/orders` | [List orders](https://apidocs.shiprocket.in/api/v1/ops/listOrders/) |
| GET | `/shipments/{shipment_id}` | [Get specific shipment](https://apidocs.shiprocket.in/api/v1/ops/getShipment/) |
| POST | `/orders/create/adhoc` | [Create custom order](https://apidocs.shiprocket.in/api/v1/ops/createOrder/) |
| POST | `/orders/update/adhoc` | [Update order](https://apidocs.shiprocket.in/api/v1/ops/updateOrder/) |
| POST | `/orders/create/return` | [Create return order](https://apidocs.shiprocket.in/api/v1/ops/createReturnOrder/) |
| POST | `/courier/assign/awb` | [Assign AWB](https://apidocs.shiprocket.in/api/v1/ops/assignAwb/) |
| POST | `/courier/generate/pickup` | [Schedule/retry pickup](https://apidocs.shiprocket.in/api/v1/ops/requestPickup/) |
| POST | `/orders/cancel` | [Cancel order](https://apidocs.shiprocket.in/api/v1/ops/cancelOrders/) |
| POST | `/orders/cancel/shipment/awbs` | [Cancel shipment by AWB](https://apidocs.shiprocket.in/api/v1/ops/cancelShipments/) |

Notes:

- AWBs are strings, even when they contain only digits.
- The bulk tracking request supports at most 50 AWB strings per call. Body: `{"awbs":["EXAMPLE-AWB-001","EXAMPLE-AWB-002"]}`. Its usual response keys are the AWBs themselves; also handle a top-level error response.
- Tracking by order ID uses the store/channel order ID, unlike the order-details API, which uses Shiprocket's internal order ID. Include `channel_id` when order IDs are not unique across channels. Tracking by order returns multiple shipment entries; handle empty arrays and entries without usable tracking data.
- Check both HTTP response and the tracking-data lookup flag. HTTP 200 does not guarantee usable tracking data; `track_status: 0` may contain an error and must not overwrite a valid shipment state.
- Compare normalized numeric IDs, not human-readable labels. For example, shipment 18 can have a label such as `In Transit-AT SOURCE HUB`; codes 23, 45, 51 and 93 have empty tracking labels in the official table.

Example of a minimal illustrative single-AWB tracking response:

```json
{
  "tracking_data": {
    "track_status": 1,
    "shipment_status": 18,
    "shipment_track": [
      {
        "awb_code": "EXAMPLE-AWB-001",
        "current_status": "In Transit",
        "shipment_id": 10001
      }
    ],
    "shipment_track_activities": [
      {
        "date": "2027-01-01 10:00:00",
        "sr-status": "18",
        "sr-status-label": "IN TRANSIT",
        "activity": "Parcel moving to next hub"
      }
    ]
  }
}
```

### 4.1. Order creation, duplicates and idempotency

Official sources: [Create Custom Order](https://apidocs.shiprocket.in/api/v1/ops/createOrder/) and [Duplicates and retries](https://apidocs.shiprocket.in/guides/rate-limits-and-retries/#duplicates-and-retries).

`POST /orders/create/adhoc` accepts the merchant's own `order_id`; the response's `order_id` is Shiprocket's internal order ID. Preserve both and the returned `shipment_id`.

| Situation | Documented behaviour |
| --- | --- |
| First valid creation | Creates an order. |
| Same merchant order ID and same channel, sequential retry | Returns the existing order; does not create another. |
| Same order ID with a changed request body | Returns the existing order unchanged; use the order-update operation to modify it. |
| Concurrent creation requests with same ID and channel | At most one order exists; the competing request may return an error. Reconcile and retry with the same ID. |
| Retry using a new order ID | May create a second order, generating unwanted duplicates. |
| Cancelled order ID reused | Existing cancelled order is not a new order; use a new ID for a genuinely new order. |
| Different sales channel | The same ID is not a cross-channel idempotency guarantee. |

The public API has no generic `Idempotency-Key` header. Generate and store one merchant order ID per logical order before calling Shiprocket. Keep it stable for retries; do not generate a new ID on every attempt. Before retrying a timed-out creation, search for the order by the same ID/channel. The documented creation ID limit is 50 characters; letters, digits and hyphens are recommended.

**Before continuing with an order returned by a retry:**

- **Check its status.** The response carries the order `status` and `status_code`. If the order is cancelled, stop: AWB assignment is refused with HTTP 400 (`AWB can not be assigned as the order is canceled.`).
- **Check its contents.** If items, address or the COD amount changed since the first attempt, call `POST /orders/update/adhoc` before assigning an AWB. Repeating the creation does not apply the changes, so the old items and old COD total would ship.

**Return orders** (`POST /orders/create/return`): the [official page](https://apidocs.shiprocket.in/api/v1/ops/createReturnOrder/) says an existing ID returns the existing return order, but it also shows a 422 example, `The order id has already been taken.` Handle both: on that 422, look up the existing return order instead of creating one with a new ID.

### 4.2. Look up an order by the store/channel order ID

URL-encode the ID as appropriate. The following paths are relative to the API base URL.

```http
GET /orders?search=ORDER-1001
GET /orders?filter_by=channel_order_id&filter=ORDER-1001
```

Add `channel_id` when necessary; verify that the returned `channel_order_id` and channel match the order you intended. Search can also match AWB, and does not apply the ordinary default 30-day date window. Do not blindly accept the first result. Use the returned internal ID in:

```http
GET /orders/show/{shiprocket_order_id}
```

For tracking by the store order number, use `GET /courier/track?order_id=ORDER-1001&channel_id={channel_id}` instead. It is a tracking lookup, not a substitute for order lookup when no AWB exists.

### 4.3. AWB assignment failure and safe retry

If order creation succeeded but AWB assignment failed (e.g., insufficient wallet balance), **do not create a second order**. Resolve the cause, then reuse the existing shipment ID with:

```http
POST /courier/assign/awb
```

Illustrative request (forward shipment; choose an eligible courier or omit optional `courier_id`):

```json
{
  "shipment_id": 123456789,
  "courier_id": 10,
  "is_return": 0
}
```

`is_return` is a **required** field: 0 for a forward shipment, 1 for a return. Shiprocket also works it out from the order, but send it every time.

| Response field | Interpretation |
| --- | --- |
| `awb_assign_status: 1` | Assignment succeeded; persist `response.data.awb_code` and courier/shipment information. |
| `awb_assign_status: 0` | Assignment failed; consult the error or courier-specific reason. |
| `status_code: 350` | Wallet balance below required minimum. This is an application error code, not an HTTP or shipment status. |

A failure can return HTTP 200. Check body fields as well as the HTTP result.

**Retry algorithm:**

1. Persist created order/shipment IDs before requesting the AWB.
2. **Always** call `GET /shipments/{shipment_id}` and check `data.awb` before repeating an assignment, whatever the failure was.
3. If AWB exists, persist/reconcile that AWB; do not reassign merely because the original request timed out.
4. If AWB is absent, address the actual failure (e.g., replenish wallet balance or correct serviceability) and retry using the same shipment ID.
5. If the shipment already has an AWB, an ordinary duplicate assignment is documented to be refused without a second assignment. Do not send `status: "reassign"` as a retry. Reassign is a deliberate change of courier, can book a new AWB and involves wallet debits/credits. The current guide allows at most three AWB assignments per shipment per calendar day including the first assignment, with other eligibility restrictions.
6. Treat a definitive assignment failure and a network timeout as distinct cases. Serialize concurrent operations per shipment and persist the provider response.

**Official pages disagree on repeating an assignment.** The [assign AWB page](https://apidocs.shiprocket.in/api/v1/ops/assignAwb/) says a repeat without `reassign` is refused and charges nothing. The [order lifecycle guide](https://apidocs.shiprocket.in/guides/order-lifecycle/) says not to repeat it after a timeout, because a second assignment charges the wallet again. Step 2 is safe under either reading.

Source: [Assign AWB](https://apidocs.shiprocket.in/api/v1/ops/assignAwb/) and [safe retry guidance](https://apidocs.shiprocket.in/guides/rate-limits-and-retries/#duplicates-and-retries).

### 4.4. Pickup retry and cancellation scope

- When a failed pickup is eligible for retry, call `POST /courier/generate/pickup` with the relevant `shipment_id` and `status: "retry"`; if already in the pickup queue, the duplicate request can be refused. An immediate pickup request can return HTTP 200 with `pickup_status: 0`, which means the pickup **failed**; only `pickup_status: 1` is a success.
- `POST /orders/cancel` takes an `ids` array of internal Shiprocket order IDs and cancels orders; an already cancelled order may be acknowledged as a duplicate request. **HTTP 200 does not prove the order is cancelled.** Once an AWB is assigned, the order shows Cancellation Requested until the courier confirms, and a 200 can also mean the order was `successfully requested for RTO`. Refund and restock only after confirmation (shipment status 8, or the order read back as cancelled).
- `POST /orders/cancel/shipment/awbs` cancels the shipment by AWB, not necessarily the entire order. Before eligible pickup/dispatch, cancelling the shipment can release its AWB and return the order to New for re-shipping. Reconcile actual provider state and confirm cancellation rather than inferring completion from a request response alone.
- **Cut-off:** treat "Out for Pickup" (19) as the last point for cancelling. The cancel shipment page says to cancel before Out for Pickup, while the lifecycle guide says before pickup, so a cancellation after 19 may be refused. After pickup, the API refuses it and the parcel goes on to delivery or RTO.
- **Automatic cancellation:** Shiprocket [cancels a shipment itself](https://apidocs.shiprocket.in/guides/order-lifecycle/#cancellation-and-refunds) when its pickup has not happened several days after it was requested. The order goes back to New. A status 8 may therefore arrive when nobody cancelled the order.
- Carrier confirmation may be required before the cancellation wallet credit is available. Wallet credit is unrelated to your own customer refund and stock movements.
- Shiprocket documents that there is no general sandbox. Only execute production write calls for deliberate test orders/shipments, and do not assign a real courier or schedule pickup accidentally.

## 5. Webhook integration

Official reference: [Shiprocket webhook guide](https://apidocs.shiprocket.in/guides/webhooks/).

### Setup and delivery contract

- Configure the callback in the Shiprocket dashboard under **Settings > API > Webhooks**; enable the webhook and set a strong random secret.
- Use a public HTTPS URL that does not redirect, and avoid names Shiprocket rejects, such as `shiprocket`, `kartrocket` and `localhost`; the guide also advises against `sr` and `kr` keywords in the URL.
- Receive JSON over POST. The security token arrives either under `x-api-key` (default) or `Authorization`, depending on configuration. It is sent as configured, not automatically formatted as a bearer token. **This project uses `x-api-key`; choose it in the dashboard.** Our webhook route does not read `Authorization`.
- The documented webhook authentication is a shared token, not an HMAC signature. Validate it against the configured secret; do not log secrets.
- Real updates have a five-second request timeout. Shiprocket documents no automatic retries for failed deliveries, and normal response status/body are not consulted. Persist the event quickly and process it asynchronously.
- The setup test uses dummy AWB `123456` and shipment code 7. Acknowledge the test without changing a live order or triggering a customer notification. The setup test accepts 200, 201 or 202 within 30 seconds.
- Events can be duplicated and delivered out of order. Reconcile with the tracking API rather than assuming perfect webhook delivery. Shiprocket suggests using `awb` together with `current_timestamp` as the key of an update.

### Relevant webhook payload fields

| Field(s) | Purpose |
| --- | --- |
| `awb`, `return_awb_code` | Forward/current and separate RTO tracking numbers. |
| `order_id`, `sr_order_id`, `channel_id` | Channel order ID, Shiprocket internal order ID, and sales channel. |
| `shipment_status_id`, `shipment_status` | Authoritative shipment ID and label for that update. |
| `current_status_id`, `current_status` | Independent order code and label. |
| `courier_name`, `shipping_method` | Carrier and delivery method. |
| `is_return` | 1 = reverse order; 0 = forward order. RTO on a forward order can still have 0. |
| `pickup_address_id`, `awb_assigned_date`, `pickup_scheduled_date` | Pickup location and scheduling metadata. |
| `current_timestamp`, `date`, `scans` | Notification timestamp, matching scan time and scan history. |
| `pickup_exception_reason`, `pick_exception_reason_code`, `pickup_attempt_count` | Failed collection metadata. Note the exact spelling of the code field. |
| `undelivered_reason`, `undelivered_reason_code`, `delivery_attempt_count` | NDR metadata. |
| `qc_image`, `qc_failure_reason` | Return quality-check evidence. |
| `etd`, `delivered_date` | Delivery estimate and actual delivery timestamp. |
| `pod`, `pod_status` | Proof-of-delivery availability and link/OTP indicator. |
| `charge_info` | Optional JSON-encoded charge information; internal keys not specified in the guide. |

Individual scan objects can contain `date`, `status`, `activity`, `location`, `sr-status` and `sr-status-label`. Treat scan fields as optional.

Timestamp formats: `current_timestamp` uses `DD MM YYYY HH:MM:SS`; scan dates and most other date-time fields use `YYYY-MM-DD HH:MM:SS`. The interactive API introduction documents IST (UTC+05:30) for offset-less timestamps unless a field says otherwise. Empty strings, null values and absent fields are possible; validate before parsing and preserve/normalize time-zone information explicitly.

### Webhook management endpoints

| Method | Relative path | Function |
| --- | --- | --- |
| GET | `/settings/webhook/getWebhookUrl` | Inspect webhook configuration. |
| POST | `/settings/webhook/test` | Test a callback without replacing the active configuration. |
| POST | `/settings/webhook/storeUrl` | Test and store a new callback. |
| PUT | `/settings/webhook/switch/{true\|false}` | Toggle webhook delivery. |
| GET | `/settings/webhook/download/sample` | Obtain sample payload link. |
| POST | `/settings/webhook/resend/bulk` | Request redelivery of latest tracking data. |

For bulk resend, upload a multipart CSV or TXT file with header `awb_code`, one AWB per line. Documented limits: 1–10,000 AWBs, 5 MB per file. A 202 response means background processing was accepted, not completed. Normal account/eligibility restrictions apply; see the webhook guide.

### 5.1. Test a webhook without changing your live callback

Saving the webhook through the dashboard sends a test to the proposed URL; if accepted, it becomes active. To test a separate callback **without changing the existing live URL**, use:

```http
POST /settings/webhook/test
Authorization: Bearer <api_token>
Content-Type: application/json
```

```json
{
  "url": "https://your-domain.example/webhooks/shipping",
  "key": "your-test-webhook-secret"
}
```

Use a separate test secret where appropriate. The test call returns HTTP 200 even on failure; inspect `status` in its JSON response. The built-in test sends dummy AWB 123456 with shipment ID 7; it has no documented arbitrary-status input. Do not process this as a real delivery.

The official sample payload is documented in [Webhooks — Sample body](https://apidocs.shiprocket.in/guides/webhooks/#sample-body). To obtain a downloadable sample link, use `GET /settings/webhook/download/sample`. For a live account, `POST /settings/webhook/resend/bulk` can resend the latest tracking events for eligible actual AWBs; it is not a simulator for arbitrary historical statuses.

### 5.2. Seven event-specific webhook test fixtures

The following independent minimal **synthetic test objects** use published order and shipment IDs and realistic field names. They are not captured production webhooks. Post each object separately to your test handler, rather than bundling the fixtures into an array. Real webhooks normally contain additional fields and may carry different order statuses (e.g., split shipments or reverse orders). Only the RTO Initiated order/shipment pairing is independently confirmed by the official full webhook sample; the other pairs are matching enum values used here as forward-shipment fixtures, not asserted universal provider payloads.

#### Pickup rescheduled

```json
{
  "order_id": "ORDER-1001",
  "awb": "TEST-AWB-001",
  "current_status": "PICKUP RESCHEDULED",
  "current_status_id": 13,
  "shipment_status": "PICKUP RESCHEDULED",
  "shipment_status_id": 15,
  "is_return": 0,
  "scans": []
}
```

#### Cancellation requested

```json
{
  "order_id": "ORDER-1001",
  "awb": "TEST-AWB-001",
  "current_status": "CANCELLATION REQUESTED",
  "current_status_id": 18,
  "shipment_status": "CANCELLATION REQUESTED",
  "shipment_status_id": 16,
  "is_return": 0,
  "scans": null
}
```

#### Cancelled

```json
{
  "order_id": "ORDER-1001",
  "awb": "TEST-AWB-001",
  "current_status": "CANCELED",
  "current_status_id": 5,
  "shipment_status": "CANCELLED",
  "shipment_status_id": 8,
  "is_return": 0,
  "scans": null
}
```

#### Picked up

```json
{
  "order_id": "ORDER-1002",
  "awb": "TEST-AWB-002",
  "current_status": "PICKED UP",
  "current_status_id": 51,
  "shipment_status": "PICKED UP",
  "shipment_status_id": 42,
  "is_return": 0,
  "scans": []
}
```

#### Delivered

```json
{
  "order_id": "ORDER-1002",
  "awb": "TEST-AWB-002",
  "current_status": "DELIVERED",
  "current_status_id": 7,
  "shipment_status": "DELIVERED",
  "shipment_status_id": 7,
  "is_return": 0,
  "scans": []
}
```

#### RTO initiated

```json
{
  "order_id": "ORDER-1003",
  "awb": "TEST-AWB-003",
  "current_status": "RTO INITIATED",
  "current_status_id": 15,
  "shipment_status": "RTO INITIATED",
  "shipment_status_id": 9,
  "is_return": 0,
  "scans": []
}
```

#### RTO delivered

```json
{
  "order_id": "ORDER-1003",
  "awb": "TEST-AWB-003",
  "current_status": "RTO DELIVERED",
  "current_status_id": 16,
  "shipment_status": "RTO DELIVERED",
  "shipment_status_id": 10,
  "is_return": 0,
  "scans": []
}
```

For contract tests, initialize the corresponding test orders before posting fixtures. Also test empty or null `scans`, string-based scan code IDs, `NA`, duplicate events and out-of-order delivery. Obtain captured production examples from your account or Shiprocket support if exact real event envelopes are required.

## 6. Typical shipment lifecycles (illustrative, not guaranteed)

The ID values are identifiers, **not sequential milestones**. A courier can omit intermediate states, perform repeated attempts, or issue a correction.

| Workflow | Possible sequence of shipment IDs |
| --- | --- |
| Successful forward delivery | 1 → 2 → 3 → 5 → 19 → 42 → 6 → 18 → 38 → 17 → 7 |
| Pickup exception | 3 → 19 → 20 → 15 → 19 → 42 |
| Unsuccessful delivery and reattempt | 18 → 17 → 21 → 17 → 7 |
| Return to origin | 18 → 17 → 21 → 9 → 46 → 41 → 10 → 14 |
| Customer-requested reverse shipment | 1 → 3 → 19 → 42 → 18 → 17 → 7 |
| Cancellation | 1 → 3 → 16 → 8 |

RTO is a return of the original forward shipment (typically failed delivery). A reverse shipment is a separately created return order for collection from the customer. Both can ultimately arrive at the seller, but are different workflows.

### Cancellation, RTO, and pickup exceptions — classification rules

| Category | Shipment IDs | Recommended handling |
| --- | --- | --- |
| Confirmed shipment cancellation | 8 | Shipment cancelled. Cancel and refund the order only if we asked for the cancellation; otherwise alert an admin, because Shiprocket also cancels shipments whose pickup never happened. |
| Cancellation pending | 16 | Await confirmation; do not automatically refund or restore stock. |
| Cancelled prior to dispatch | 45 | Not final in the guide. Check the shipment and order through the API; if still unresolved after 48 hours, send it to an admin. Do not refund automatically. |
| RTO requested | 74 | Requested; not proof return movement has started. |
| RTO underway | 9, 46, 78, 41 | Return in progress; 41 is out for delivery to seller, not the customer. |
| RTO delivery exception | 40 | Monitor/reconcile failed return-leg delivery. |
| RTO received | 10 | Carrier confirms delivery back to seller; record actual warehouse receipt separately. |
| RTO receipt acknowledged | 14 | Seller acknowledged receipt; final in the tracking guide. |
| Pickup failed or moved | 13, 15, 20 | Active shipment requiring scheduling/operational follow-up; not a cancellation. |
| Collected | 42 | Courier took possession; not yet delivered. |
| Partial delivered | 23 | Final shipment classification but fulfilment or financial resolution may still be incomplete. |
| Lost, destroyed, damaged or disposed of | 12, 24, 25, 44, 87 | Final. Alert an admin; do not refund automatically. |
| Lost in a warehouse / untraceable | 93, 76 | Not final in the guide. Check through the API; if still unresolved after 48 hours, send it to an admin. |
| Destination hub / overseas warehouse | 38, 56 | Non-final transit milestones. |

Not all intermediate IDs occur in every workflow; the sample sequence is illustrative, not a numeric state machine.

The 48-hour limit is our own choice, not a Shiprocket rule.

**Never decide from the status text.** Use `shipment_status_id` only. Searching labels for words such as "cancel", "rto" or "returned" also matches 16, 45, 74 and 40, which are not confirmed cancellations or returns. If `shipment_status_id` is missing, do not use `current_status_id` in its place; look the shipment up through the tracking API.

NDR handling:

- `GET /ndr/all`: view non-delivery cases.
- `POST /ndr/{awb}/action`: submit an action; the documented options are `re-attempt`, `fake-attempt` and `return`, with action-specific fields.
- Monitor the actual SLA and courier policy rather than assuming every courier will make a fixed number of attempts.
- Treat status 21 as an actionable failure, not a completed cancellation. Read the failure reasons and attempt counters.
- [Official NDR guide](https://apidocs.shiprocket.in/guides/ndr-workflow/) and [reverse returns guide](https://apidocs.shiprocket.in/guides/returns-workflow/).

## 7. Recommended backend implementation (application design, not an official Shiprocket requirement)

For a domestic ecommerce integration:

1. Keep provider shipment state and your own business order state in separate fields. Store Shiprocket order ID, shipment ID, actual AWB, any return AWB, channel ID, raw shipment status ID/label and raw order status ID/label.
2. Preserve every received event in a durable inbox/event-history table; include received timestamp, provider event time, event fingerprint and raw payload. Protect personal information through access controls, redaction and retention rules.
3. Acknowledge authenticated webhooks promptly after durable acceptance. Process them through an asynchronous worker.
4. Deduplicate by a stable event fingerprint or equivalent deterministic key scoped to the shipment. Do not deduplicate by shipment status ID alone: two distinct scans may share the same ID.
5. Use relevant scan or event time, not code magnitude or arrival time, to distinguish old updates. Track missing timestamps explicitly; reconcile ambiguous or conflicting state using the tracking API.
6. Make DB mutations and notification generation idempotent (e.g., transactional inbox/outbox). Replaying a delivery event must not trigger duplicate customer messages, refund operations or inventory movements.
7. Treat terminality as a tracking hint, not an immutable business-state transition. A correction, return workflow or later RTO acknowledgement may still be legitimate.
8. Periodically reconcile active, stale and unresolved shipments through tracking endpoints; selectively reconcile recently terminal shipments as appropriate. Use bulk tracking or webhook resend where suitable.
9. Accept unknown IDs, numeric strings and new JSON fields without dropping the entire event. Do not map unknown codes to a successful shipment or a terminal state.
10. Update an order with multiple shipments only after evaluating all required shipment legs and items. For example, one delivered parcel is not sufficient evidence that all products have been delivered.

### Store decisions (agreed 2027-01-01)

| Case | Decision |
| --- | --- |
| Returned parcel (RTO) | Refund and restock only when it is back with us: shipment status 10. Not at 74, 9, 46, 78, 41 or 40. |
| Lost, damaged or partly delivered parcel | Alert an admin. Never refund automatically. |

### Optional customer-facing status mapping

This is a suggested **domestic forward-shipment** presentation policy, not an exhaustive provider mapping. Preserve the raw codes for operational use and adjust the labels for reverse shipments.

| Example IDs | Suggested customer-facing status |
| --- | --- |
| 1, 2, 3, 4, 5, 15, 27 | Preparing shipment |
| 19 | Awaiting courier pickup |
| 42 | Picked up |
| 6, 18, 38 | Shipped / in transit |
| 17 | Out for delivery |
| 7 | Delivered |
| 8 | Shipment cancelled |
| 16, 45 | Cancellation being confirmed |
| 13, 20 | Pickup issue |
| 21 | Delivery attempt unsuccessful |
| 22 | Delivery delayed |
| 74 | Return requested |
| 9, 40, 41, 46, 78 | Returning to seller |
| 10, 14 | Returned to seller |
| 12, 23, 24, 25, 39, 44, 76, 77, 93 | Shipment issue — support review needed |

Other statuses should be classified with a context-aware rule or a generic tracking update. Do not assume that a final shipment code automatically means refund, payout, stock restoration or completed sale.

### Rust example: official terminal ID set

```rust
/// Classification documented in the Shiprocket tracking guide,
/// verified 2027-01-01. Unclassified IDs (including 43, 68, 75) are non-final by default.
pub fn is_final_shipment_status(id: u32) -> bool {
    matches!(id, 7 | 8 | 10 | 12 | 14 | 23 | 24 | 25 | 26 | 44 | 87 | 96)
}
```

Use this against a normalized **shipment** ID, never the webhook's order-level `current_status_id`.

### Suggested regression tests

- Webhook order code 15 and shipment code 9: shipment resolves to RTO initiated.
- Shipment code 15 by itself: resolves to pickup rescheduled.
- Duplicate delivered events: no duplicate side effects.
- Later arrival of an older in-transit scan after delivery: preserve newer state or reconcile ambiguity.
- Reverse shipment with code 7: mark reverse leg delivered, not a new sale delivery.
- Numeric scan code `"18"`, integer `18`, and `"NA"`: parse valid IDs, retain unmapped scan.
- Supplemental shipment codes 43, 68 and 75: preserve as known documented IDs with unverified terminal classification; use non-final fallback. For wholly unknown codes, retain numeric ID and label without assuming successful delivery.
- Order code 42 vs shipment code 42: archived order vs picked-up shipment; verify dictionary separation.
- Order code 18 vs shipment code 18: cancellation requested vs in transit; verify dictionary separation.
- Same channel/order ID retried after a timeout: recover the existing order rather than creating a new ID.
- Concurrent creation or AWB retry: no duplicate logical order and no unintended courier reassignment; ambiguous outcomes trigger lookup.
- Low wallet balance (`status_code: 350` with `awb_assign_status: 0`): keep created order and shipment IDs for retry after remediation.
- Already assigned AWB: reconcile `data.awb` and never send reassign solely as a retry.
- Shipment cancelled while order remains new/active: do not mistakenly cancel the entire order.
- Codes 45 and 93: do not mark final based on their labels.
- Tracking lookup with HTTP 200 and `track_status: 0`: no successful state change.
- Dummy webhook AWB `123456`: no real-order side effects.
- Partial delivery and split orders: do not mark all order items delivered.
- Missing, null, empty or unknown additional fields: handle safely without rejecting legitimate updates.

## 8. Official documentation and glossary

- [Tracking status guide — authoritative current list](https://apidocs.shiprocket.in/guides/tracking-statuses/)
- [API documentation](https://apidocs.shiprocket.in/)
- [Interactive Orders reference — full published order enum under Filters → status](https://apidocs.shiprocket.in/api/v1/#tag/orders)
- [Webhook status table — supplemental shipment IDs](https://apidocs.shiprocket.in/guides/webhooks/#status-codes)
- [Create Custom Order](https://apidocs.shiprocket.in/api/v1/ops/createOrder/)
- [List orders and look up by channel order ID](https://apidocs.shiprocket.in/api/v1/ops/listOrders/)
- [Assign AWB](https://apidocs.shiprocket.in/api/v1/ops/assignAwb/)
- [Get specific shipment](https://apidocs.shiprocket.in/api/v1/ops/getShipment/)
- [Duplicates, retries and no general sandbox](https://apidocs.shiprocket.in/guides/rate-limits-and-retries/)
- [Test a webhook without storing it](https://apidocs.shiprocket.in/api/v1/ops/sendTestWebhook/)
- [Forward order lifecycle and order/shipment distinction](https://apidocs.shiprocket.in/guides/order-lifecycle/#order-status-vs-shipment-status)
- [Webhook payload, setup, authentication and resend](https://apidocs.shiprocket.in/guides/webhooks/)
- [Tracking webhook JSON Schema](https://apidocs.shiprocket.in/api/v1/webhooks/tracking.schema.json)
- [NDR workflow](https://apidocs.shiprocket.in/guides/ndr-workflow/)
- [Reverse returns workflow](https://apidocs.shiprocket.in/guides/returns-workflow/)
- [Official Postman API collection — older shipment code list](https://www.postman.com/shiprocketdev/shiprocket-dev-s-public-workspace/documentation/qu05zax/shiprocket-api?entity=request-8407119-80d9bf7d-4132-4a1b-8834-0a40d27f58a5)

| Abbreviation | Meaning |
| --- | --- |
| AWB | Air Waybill (tracking number) |
| RTO | Return to Origin |
| NDR | Non-Delivery Report |
| NPR | Non-Pickup Reason |
| OFD | Out for Delivery |
| OFP | Out for Pickup |
| QC | Quality Check |
| FC | Fulfilment Centre |
| SRF | Shiprocket Fulfilment |
| POD | Proof of Delivery |
| EDD / ETD | Estimated delivery date / time |
| COD | Cash on Delivery |

**Remaining documentation uncertainty:** The published order-filter enumeration and shipment tables are now both available; the three supplemental shipment states have no verified terminal classification. The full official webhook schema and RTO Initiated example are available, but the seven event-specific fixtures here are not seven production captures. Ask Shiprocket for authentic event samples only if exact provider envelopes are necessary, or for details of unclassified codes and contradictions in official lists.

**Maintenance:** Review the interactive Orders table, tracking guide and webhook schema when adding new carrier integrations or updating your status mappings. This dated reference is not a guarantee that the provider will never add or alter a code. Keep raw IDs/labels, use strict namespace separation, and accept future codes defensively.
