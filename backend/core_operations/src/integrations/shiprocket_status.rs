//! What each Shiprocket shipment status means to us.
//!
//! One row per `shipment_status_id` in Shiprocket's tracking guide (checked 2027-01-01, see
//! `docs/shiprocket-status-codes.md`). Webhooks also carry `current_status_id`, which is a
//! different list with the same numbers (order statuses). Never look those up here.

use core_db_entities::entity::sea_orm_active_enums::ShipmentStatus;

/// Where the parcel is. An update without a time cannot move it back to an earlier stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CourierStage {
    BeforePickup,
    WithCourier,
    Returning,
}

/// What a status does to the order. Everything else only updates the tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourierEffect {
    None,
    Delivered,
    /// The parcel is back with us: the only return status that refunds and restocks.
    ReturnedToUs,
    /// Refunds only if we asked for the cancellation.
    Cancelled,
    /// Lost, damaged, partly delivered: a person decides. Never refunded automatically.
    NeedsAdmin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourierStatus {
    pub label: &'static str,
    /// Shown to the customer.
    pub customer: &'static str,
    pub shipment: ShipmentStatus,
    /// `Shipments.logistics_status`; also decides whether the order can still be cancelled.
    pub logistics: &'static str,
    pub stage: CourierStage,
    pub effect: CourierEffect,
}

/// Cancellation requested, cancelled before dispatch, untraceable, lost in a warehouse: none of these
/// is final, but Shiprocket may never send anything after them.
pub fn may_stay_unresolved(id: i32) -> bool {
    matches!(id, 16 | 45 | 76 | 93)
}

/// Shiprocket sends nothing more about the parcel after these.
pub const FINAL_STATUSES: [i32; 12] = [7, 8, 10, 12, 14, 23, 24, 25, 26, 44, 87, 96];

/// `None` for a number Shiprocket has not documented. Callers keep the last known state.
pub fn courier_status(id: i32) -> Option<CourierStatus> {
    use CourierEffect as E;
    use CourierStage::*;
    use ShipmentStatus as S;

    const PREPARING: &str = "Preparing shipment";
    const IN_TRANSIT: &str = "In transit";
    const RETURNING: &str = "Returning to seller";
    const PROBLEM: &str = "Shipment problem - contact support";
    const CANCELLING: &str = "Cancellation being confirmed";
    // `Shipments.logistics_status` values. The first two still allow cancelling.
    const READY: &str = "ready_to_ship";
    const PICKUP: &str = "pickup_scheduled";
    const OUT_FOR_PICKUP: &str = "out_for_pickup";
    const UNCONFIRMED: &str = "cancellation_unconfirmed";
    const MOVING: &str = "in_transit";
    const RTO: &str = "rto_initiated";

    let (label, customer, shipment, logistics, stage, effect) = match id {
        1 => (
            "AWB Assigned",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        2 => (
            "Label Generated",
            PREPARING,
            S::LabelGenerated,
            READY,
            BeforePickup,
            E::None,
        ),
        3 => (
            "Pickup Generated",
            PREPARING,
            S::PickupScheduled,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        4 => (
            "Pickup Queued",
            PREPARING,
            S::PickupScheduled,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        5 => (
            "Manifest Generated",
            PREPARING,
            S::ManifestGenerated,
            READY,
            BeforePickup,
            E::None,
        ),
        6 => (
            "Shipped",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        7 => (
            "Delivered",
            "Delivered",
            S::Delivered,
            "delivered",
            WithCourier,
            E::Delivered,
        ),
        8 => (
            "Cancelled",
            "Shipment cancelled",
            S::Cancelled,
            "cancelled",
            BeforePickup,
            E::Cancelled,
        ),
        9 => (
            "RTO Initiated",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        10 => (
            "RTO Delivered",
            "Returned to seller",
            S::RtoDelivered,
            "rto_delivered",
            Returning,
            E::ReturnedToUs,
        ),
        11 => (
            "Pending",
            PREPARING,
            S::Pending,
            READY,
            BeforePickup,
            E::None,
        ),
        12 => ("Lost", PROBLEM, S::Lost, MOVING, WithCourier, E::NeedsAdmin),
        13 => (
            "Pickup Error",
            "Pickup issue",
            S::Failed,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        // Final, but the refund belongs to 10. Without a 10 an admin has to check.
        14 => (
            "RTO Acknowledged",
            "Returned to seller",
            S::RtoInitiated,
            RTO,
            Returning,
            E::NeedsAdmin,
        ),
        15 => (
            "Pickup Rescheduled",
            PREPARING,
            S::PickupScheduled,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        16 => (
            "Cancellation Requested",
            CANCELLING,
            S::PickupScheduled,
            UNCONFIRMED,
            BeforePickup,
            E::None,
        ),
        17 => (
            "Out For Delivery",
            "Out for delivery",
            S::OutForDelivery,
            "out_for_delivery",
            WithCourier,
            E::None,
        ),
        18 => (
            "In Transit",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        19 => (
            "Out For Pickup",
            "Awaiting courier pickup",
            S::PickupScheduled,
            OUT_FOR_PICKUP,
            BeforePickup,
            E::None,
        ),
        20 => (
            "Pickup Exception",
            "Pickup issue",
            S::Failed,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        21 => (
            "Undelivered",
            "Delivery attempt unsuccessful",
            S::Failed,
            MOVING,
            WithCourier,
            E::None,
        ),
        22 => (
            "Delayed",
            "Delivery delayed",
            S::Delayed,
            MOVING,
            WithCourier,
            E::None,
        ),
        23 => (
            "Partial Delivered",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::NeedsAdmin,
        ),
        24 => (
            "Destroyed",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::NeedsAdmin,
        ),
        25 => (
            "Damaged",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::NeedsAdmin,
        ),
        26 => (
            "Fulfilled",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        27 => (
            "Pickup Booked",
            PREPARING,
            S::PickupScheduled,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        38 => (
            "Reached Destination Hub",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        39 => (
            "Misrouted",
            "Delivery delayed",
            S::Delayed,
            MOVING,
            WithCourier,
            E::None,
        ),
        40 => (
            "RTO Delivery Attempt Failed",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        41 => (
            "RTO Out For Delivery",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        42 => (
            "Picked Up",
            "Picked up",
            S::PickedUp,
            "pickup_completed",
            WithCourier,
            E::None,
        ),
        43 => (
            "Self Fulfilled",
            PREPARING,
            S::Pending,
            READY,
            BeforePickup,
            E::None,
        ),
        44 => (
            "Disposed Off",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::NeedsAdmin,
        ),
        45 => (
            "Cancelled Before Dispatch",
            CANCELLING,
            S::Failed,
            UNCONFIRMED,
            BeforePickup,
            E::None,
        ),
        46 => (
            "RTO In Transit",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        47 => (
            "QC Failed",
            PROBLEM,
            S::Failed,
            OUT_FOR_PICKUP,
            BeforePickup,
            E::None,
        ),
        48 => (
            "Reached Warehouse",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        49 => (
            "Custom Cleared",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        50 => (
            "In Flight",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        51 => (
            "Handover To Courier",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        52 => (
            "Shipment Booked",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        54 => (
            "In Transit Overseas",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        55 => (
            "Connection Aligned",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        56 => (
            "Reached Overseas Warehouse",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        57 => (
            "Custom Cleared Overseas",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        59 => (
            "Box Packing",
            PREPARING,
            S::ManifestGenerated,
            READY,
            BeforePickup,
            E::None,
        ),
        60 => (
            "FC Allocated",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        61 => (
            "Picklist Generated",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        62 => (
            "Ready To Pack",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        63 => (
            "Packed",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        67 => (
            "FC Manifest Generated",
            PREPARING,
            S::ManifestGenerated,
            READY,
            BeforePickup,
            E::None,
        ),
        68 => (
            "Processed At Warehouse",
            PREPARING,
            S::ManifestGenerated,
            READY,
            BeforePickup,
            E::None,
        ),
        71 => (
            "Handover Exception",
            "Pickup issue",
            S::Failed,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        72 => (
            "Packed Exception",
            "Pickup issue",
            S::Failed,
            READY,
            BeforePickup,
            E::None,
        ),
        73 => (
            "On Hold",
            "Delivery delayed",
            S::Delayed,
            READY,
            BeforePickup,
            E::None,
        ),
        74 => (
            "RTO Requested",
            "Return requested",
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        75 => (
            "RTO Lock",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        76 => (
            "Untraceable",
            PROBLEM,
            S::Lost,
            MOVING,
            WithCourier,
            E::None,
        ),
        77 => (
            "Issue Related To The Recipient",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::None,
        ),
        78 => (
            "Reached Back At Seller City",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        79 => (
            "Rider Assigned",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        80 => (
            "Rider Unassigned",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        81 => (
            "Rider Reached Pickup",
            "Awaiting courier pickup",
            S::PickupScheduled,
            OUT_FOR_PICKUP,
            BeforePickup,
            E::None,
        ),
        82 => (
            "Rider Reached Drop",
            "Out for delivery",
            S::OutForDelivery,
            "out_for_delivery",
            WithCourier,
            E::None,
        ),
        83 => (
            "Searching For Rider",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        84 => (
            "Reached Customs Overseas",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        85 => (
            "On Hold At Customs Overseas",
            "Delivery delayed",
            S::Delayed,
            MOVING,
            WithCourier,
            E::None,
        ),
        86 => (
            "Processing In Customs Overseas",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        87 => (
            "Destroyed Overseas",
            PROBLEM,
            S::Failed,
            MOVING,
            WithCourier,
            E::NeedsAdmin,
        ),
        88 => (
            "Rider Scheduled",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        89 => (
            "Rider Reassigned",
            PREPARING,
            S::AwbAssigned,
            READY,
            BeforePickup,
            E::None,
        ),
        90 => (
            "En Route To Destination",
            IN_TRANSIT,
            S::InTransit,
            MOVING,
            WithCourier,
            E::None,
        ),
        91 => (
            "Returned To Warehouse",
            RETURNING,
            S::RtoInitiated,
            RTO,
            Returning,
            E::None,
        ),
        93 => (
            "Warehouse Lost",
            PROBLEM,
            S::Lost,
            UNCONFIRMED,
            BeforePickup,
            E::None,
        ),
        94 => (
            "Collection Booked",
            PREPARING,
            S::PickupScheduled,
            PICKUP,
            BeforePickup,
            E::None,
        ),
        95 => (
            "Out For Collection",
            "Awaiting courier pickup",
            S::PickupScheduled,
            OUT_FOR_PICKUP,
            BeforePickup,
            E::None,
        ),
        96 => (
            "Collection Complete",
            "Delivered",
            S::Delivered,
            "delivered",
            WithCourier,
            E::Delivered,
        ),
        _ => return None,
    };
    Some(CourierStatus {
        label,
        customer,
        shipment,
        logistics,
        stage,
        effect,
    })
}

/// A status number, which Shiprocket sends as a number or as text ("18", "NA", "").
pub fn parse_shiprocket_status_id(value: Option<&serde_json::Value>) -> Option<i32> {
    let value = value?;
    let id = match value.as_str() {
        Some(text) => text.trim().parse().ok(),
        None => value.as_i64(),
    };
    id.and_then(|id| i32::try_from(id).ok())
}

/// Human-readable label for a `shipment_status_id`.
pub fn shiprocket_status_label_for_id(id: i32) -> String {
    courier_status(id).map_or_else(
        || format!("Shiprocket status ({id})"),
        |status| status.label.to_string(),
    )
}

/// Short, customer-facing line for order tracking UI.
pub fn customer_tracking_label(status_id: Option<i32>, line: Option<&ShipmentStatus>) -> String {
    if let Some(status) = status_id.and_then(courier_status) {
        return status.customer.to_string();
    }

    match line {
        Some(ShipmentStatus::Pending) | None => "Preparing shipment".to_string(),
        Some(ShipmentStatus::AwbAssigned)
        | Some(ShipmentStatus::LabelGenerated)
        | Some(ShipmentStatus::ManifestGenerated)
        | Some(ShipmentStatus::PickupScheduled) => {
            "Courier assigned - preparing pickup".to_string()
        }
        Some(ShipmentStatus::PickedUp) | Some(ShipmentStatus::InTransit) => {
            "In transit".to_string()
        }
        Some(ShipmentStatus::OutForDelivery) => "Out for delivery".to_string(),
        Some(ShipmentStatus::Delivered) => "Delivered".to_string(),
        Some(ShipmentStatus::RtoInitiated) => "Return in progress".to_string(),
        Some(ShipmentStatus::RtoDelivered) => "Returned".to_string(),
        Some(ShipmentStatus::Cancelled) => "Shipment cancelled".to_string(),
        Some(ShipmentStatus::Lost) | Some(ShipmentStatus::Failed) => {
            "Shipment problem - contact support".to_string()
        }
        Some(ShipmentStatus::Delayed) => "Delivery delayed".to_string(),
    }
}

/// `None` for an unknown number: keep the state the shipment already has.
pub fn map_shiprocket_id_to_shipment_status(id: i32) -> Option<ShipmentStatus> {
    courier_status(id).map(|status| status.shipment)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every number in Shiprocket's guide (checked 2027-01-01), grouped by what it means to us.
    const DOCUMENTED: [(&str, &[i32]); 15] = [
        ("awb_assigned", &[1, 52, 60, 61, 62, 63, 79, 80, 83, 88, 89]),
        ("label_generated", &[2]),
        ("pickup_scheduled", &[3, 4, 15, 16, 19, 27, 81, 94, 95]),
        ("manifest_generated", &[5, 59, 67, 68]),
        ("pending", &[11, 43]),
        ("picked_up", &[42]),
        (
            "in_transit",
            &[6, 18, 26, 38, 48, 49, 50, 51, 54, 55, 56, 57, 84, 86, 90],
        ),
        ("out_for_delivery", &[17, 82]),
        ("delivered", &[7, 96]),
        ("delayed", &[22, 39, 73, 85]),
        ("rto_initiated", &[9, 14, 40, 41, 46, 74, 75, 78, 91]),
        ("rto_delivered", &[10]),
        ("cancelled", &[8]),
        ("lost", &[12, 76, 93]),
        (
            "failed",
            &[13, 20, 21, 23, 24, 25, 44, 45, 47, 71, 72, 77, 87],
        ),
    ];

    #[test]
    fn every_documented_number_has_its_own_meaning() {
        use sea_orm::ActiveEnum;
        let mut seen = std::collections::BTreeSet::new();
        for (expected, ids) in DOCUMENTED {
            for id in ids {
                let status = courier_status(*id).unwrap_or_else(|| panic!("{id} is missing"));
                assert_eq!(status.shipment.to_value(), expected, "status {id}");
                assert!(!status.label.is_empty() && !status.customer.is_empty());
                assert!(seen.insert(*id), "{id} is listed twice");
            }
        }
        assert_eq!(seen.len(), 78);
        let known: Vec<i32> = (-5..2000)
            .filter(|id| courier_status(*id).is_some())
            .collect();
        assert_eq!(known, seen.into_iter().collect::<Vec<_>>());
    }

    #[test]
    fn only_these_numbers_change_an_order() {
        let with = |effect: CourierEffect| -> Vec<i32> {
            (0..200)
                .filter(|id| courier_status(*id).is_some_and(|s| s.effect == effect))
                .collect()
        };
        assert_eq!(with(CourierEffect::Delivered), [7, 96]);
        assert_eq!(with(CourierEffect::ReturnedToUs), [10]);
        assert_eq!(with(CourierEffect::Cancelled), [8]);
        assert_eq!(
            with(CourierEffect::NeedsAdmin),
            [12, 14, 23, 24, 25, 44, 87]
        );
        for id in [1, 3, 15, 16, 19, 41, 45, 74, 9] {
            assert_eq!(courier_status(id).unwrap().effect, CourierEffect::None);
        }
    }

    #[test]
    fn labels_match_the_guide() {
        for (id, label) in [
            (1, "AWB Assigned"),
            (3, "Pickup Generated"),
            (15, "Pickup Rescheduled"),
            (16, "Cancellation Requested"),
            (38, "Reached Destination Hub"),
            (41, "RTO Out For Delivery"),
            (45, "Cancelled Before Dispatch"),
        ] {
            assert_eq!(shiprocket_status_label_for_id(id), label);
        }
        assert_eq!(
            shiprocket_status_label_for_id(999),
            "Shiprocket status (999)"
        );
    }

    #[test]
    fn customers_see_the_real_situation() {
        for (id, text) in [
            (15, "Preparing shipment"),
            (16, "Cancellation being confirmed"),
            (45, "Cancellation being confirmed"),
            (38, "In transit"),
            (41, "Returning to seller"),
            (10, "Returned to seller"),
            (21, "Delivery attempt unsuccessful"),
            (23, "Shipment problem - contact support"),
        ] {
            assert_eq!(customer_tracking_label(Some(id), None), text, "status {id}");
        }
        // A number we do not know falls back to the last state we did understand.
        assert_eq!(
            customer_tracking_label(Some(999), Some(&ShipmentStatus::PickedUp)),
            customer_tracking_label(None, Some(&ShipmentStatus::PickedUp))
        );
    }
}
