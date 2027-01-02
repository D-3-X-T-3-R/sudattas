SET character_set_client = utf8mb4;

-- Never drop anything here: a database that already has these tables must stop the load.
CREATE DATABASE IF NOT EXISTS `SUDATTAS`;
USE `SUDATTAS`;

SET FOREIGN_KEY_CHECKS = 0;

-- ============================================================================
-- CORE TABLES (Production-Ready)
-- ============================================================================

-- Lookup table for user roles
CREATE TABLE `UserRoles` (
    `RoleID` bigint NOT NULL AUTO_INCREMENT,
    `RoleName` varchar(255) NOT NULL,
    PRIMARY KEY (`RoleID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `UserRoles` (`RoleName`) VALUES
  ('customer'),
  ('admin'),
  ('super_admin');

-- Lookup table for user statuses
CREATE TABLE `UserStatuses` (
    `id` BIGINT NOT NULL AUTO_INCREMENT,
    `code` VARCHAR(50) NOT NULL UNIQUE,
    PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `UserStatuses` (`code`) VALUES
  ('active'),
  ('inactive'),
  ('suspended');

-- Lookup table for product ProductCategories
CREATE TABLE `ProductCategories` (
    `CategoryID` bigint NOT NULL AUTO_INCREMENT,
    `Name` varchar(255) NOT NULL,
    PRIMARY KEY (`CategoryID`),
    UNIQUE KEY `uq_category_name` (`Name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `ProductCategories` (`Name`) VALUES
  ('Sarees'),
  ('Kurtis & Tunics'),
  ('Dresses'),
  ('Lehengas'),
  ('Blouses'),
  ('Ethnic Sets'),
  ('Casual Wear'),
  ('Formal Wear'),
  ('Loungewear'),
  ('Jewellery'),
  ('Bags & Clutches'),
  ('Footwear'),
  ('Accessories'),
  ('Home & Living'),
  ('Gifting');

-- Lookup table for Fabrics (for product metadata)
CREATE TABLE `Fabrics` (
    `FabricID` bigint NOT NULL AUTO_INCREMENT,
    `Name` varchar(100) NOT NULL,
    PRIMARY KEY (`FabricID`),
    UNIQUE KEY `uq_fabric_name` (`Name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `Fabrics` (`Name`) VALUES
  ('Cotton'),
  ('Silk'),
  ('Linen'),
  ('Chiffon'),
  ('Georgette'),
  ('Crepe'),
  ('Organza'),
  ('Net'),
  ('Rayon'),
  ('Viscose'),
  ('Satin'),
  ('Velvet'),
  ('Brocade'),
  ('Khadi'),
  ('Muslin'),
  ('Tussar Silk'),
  ('Banarasi Silk'),
  ('Art Silk'),
  ('Polyester'),
  ('Cotton Silk');

-- Lookup table for Weaves (for product metadata)
CREATE TABLE `Weaves` (
    `WeaveID` bigint NOT NULL AUTO_INCREMENT,
    `Name` varchar(100) NOT NULL,
    PRIMARY KEY (`WeaveID`),
    UNIQUE KEY `uq_weave_name` (`Name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `Weaves` (`Name`) VALUES
  ('Plain'),
  ('Twill'),
  ('Satin'),
  ('Jacquard'),
  ('Dobby'),
  ('Kanjivaram'),
  ('Banarasi'),
  ('Ikat'),
  ('Chanderi'),
  ('Kota'),
  ('Jamdani'),
  ('Handloom'),
  ('Powerloom');

-- Lookup table for Occasions (for product metadata)
CREATE TABLE `Occasions` (
    `OccasionID` bigint NOT NULL AUTO_INCREMENT,
    `Name` varchar(100) NOT NULL,
    PRIMARY KEY (`OccasionID`),
    UNIQUE KEY `uq_occasion_name` (`Name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `Occasions` (`Name`) VALUES
  ('Casual'),
  ('Work'),
  ('Festive'),
  ('Wedding'),
  ('Party'),
  ('Puja'),
  ('Bridal'),
  ('Daily Wear'),
  ('Evening'),
  ('Formal');

-- Table structure for table `Users`
-- auth_provider distinguishes the login method for each account.
-- Exactly one provider path is valid per row, enforced by the check constraint:
--   email  → password_hash NOT NULL, google_sub IS NULL
--   google → google_sub NOT NULL,    password_hash IS NULL
CREATE TABLE `Users` (
    `UserID` bigint NOT NULL AUTO_INCREMENT,
    `Username` varchar(255) NOT NULL,
    `auth_provider` ENUM('email', 'google') NOT NULL DEFAULT 'email' COMMENT 'Login method for this account',
    `password_hash` varchar(255) NULL COMMENT 'Argon2id hash; NULL for google accounts',
    `google_sub` varchar(255) NULL COMMENT 'Google subject ID (sub claim); NULL for email accounts',
    `Email` varchar(255) NOT NULL UNIQUE,
    `email_verified` BOOLEAN DEFAULT FALSE,
    `email_verified_at` TIMESTAMP NULL,
    `FullName` varchar(255) DEFAULT NULL,
    `Address` text,
    `Phone` varchar(20) DEFAULT NULL,
    `user_status_id` BIGINT DEFAULT NULL,
    `role_id` BIGINT DEFAULT NULL,
    `last_login_at` TIMESTAMP NULL,
    `marketing_opt_out` BOOLEAN DEFAULT FALSE COMMENT 'P2: do not send abandoned-cart / marketing emails',
    `CreateDate` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`UserID`),
    UNIQUE KEY `uq_users_username` (`Username`),
    UNIQUE KEY `uq_users_phone` (`Phone`),
    UNIQUE KEY `uq_users_email` (`Email`),
    UNIQUE KEY `uq_users_google_sub` (`google_sub`),
    INDEX `idx_email` (`Email`),
    INDEX `idx_user_status` (`user_status_id`),
    INDEX `idx_user_role` (`role_id`),
    CONSTRAINT `fk_users_user_status`
      FOREIGN KEY (`user_status_id`) REFERENCES `UserStatuses`(`id`),
    CONSTRAINT `fk_users_role`
      FOREIGN KEY (`role_id`) REFERENCES `UserRoles`(`RoleID`),
    CONSTRAINT `chk_users_auth_fields` CHECK (
        (auth_provider = 'email'  AND password_hash IS NOT NULL AND google_sub IS NULL)
     OR (auth_provider = 'google' AND google_sub IS NOT NULL    AND password_hash IS NULL)
    )
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Lookup table for product statuses
CREATE TABLE `ProductStatuses` (
    `id` BIGINT NOT NULL AUTO_INCREMENT,
    `code` VARCHAR(50) NOT NULL UNIQUE,
    PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `ProductStatuses` (`code`) VALUES
  ('draft'),
  ('active'),
  ('archived');

CREATE TABLE `ProductMoods` (
    `MoodID` BIGINT NOT NULL AUTO_INCREMENT,
    `MoodName` VARCHAR(255) NOT NULL,
    PRIMARY KEY (`MoodID`),
    UNIQUE KEY `uq_mood_name` (`MoodName`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `ProductMoods` (`MoodName`) VALUES
  ('TANT-ER-SAAJ'),
  ('Doodh e Alta'),
  ('Amar Kolkata'),
  ('Kanchi Canvas'),
  ('Khadi Roots'),
  ('Cotton Carnival'),
  ('The Weaver''s Whisper'),
  ('Summer Softs'),
  ('Daily Diva'),
  ('Mom chitra'),
  ('Aura of Tussar'),
  ('Gamcha Fusion Series'),
  ('Silken Whispers'),
  ('Kantha Tussar Treasures'),
  ('The Jamdani Tussar Series'),
  ('Tussar Embroidered Tales');

-- Table structure for table `Products` (Enhanced for saree e-commerce)
CREATE TABLE `Products` (
    `ProductID` bigint NOT NULL AUTO_INCREMENT,
    `sku` VARCHAR(100) UNIQUE,
    `Name` varchar(255) NOT NULL,
    `slug` VARCHAR(255) UNIQUE,
    `Description` text,
    `price_paise` INT NOT NULL COMMENT 'Price in paise (₹499.00 = 49900)',
    `CategoryID` bigint NOT NULL,
    `fabric` VARCHAR(100) COMMENT 'Common values: Cotton, Silk, Linen, Chiffon, Georgette, Crepe, Organza, Net, Rayon, Viscose, Satin, Velvet, Brocade, Khadi, Muslin, Tussar Silk, Banarasi Silk, Art Silk, Polyester, Cotton Silk',
    `weave` VARCHAR(100),
    `occasion` VARCHAR(100),
    `has_blouse_piece` BOOLEAN DEFAULT TRUE,
    `care_instructions` TEXT,
    -- Product management
    `product_status_id` BIGINT DEFAULT NULL,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    `updated_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`ProductID`),
    FOREIGN KEY (`CategoryID`) REFERENCES `ProductCategories`(`CategoryID`),
    INDEX `idx_sku` (`sku`),
    INDEX `idx_slug` (`slug`),
    INDEX `idx_product_status` (`product_status_id`),
    INDEX `idx_fabric` (`fabric`),
    CONSTRAINT `fk_products_product_status`
      FOREIGN KEY (`product_status_id`) REFERENCES `ProductStatuses`(`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Many-to-many mapping between products and moods
CREATE TABLE `ProductMoodMapping` (
    `ProductID` BIGINT NOT NULL,
    `MoodID` BIGINT NOT NULL,
    PRIMARY KEY (`ProductID`, `MoodID`),
    FOREIGN KEY (`ProductID`) REFERENCES `Products`(`ProductID`) ON DELETE CASCADE,
    FOREIGN KEY (`MoodID`) REFERENCES `ProductMoods`(`MoodID`) ON DELETE CASCADE,
    INDEX `idx_mood_product` (`MoodID`, `ProductID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `OrderStatus`
CREATE TABLE `OrderStatus` (
    `StatusID` bigint NOT NULL AUTO_INCREMENT,
    `StatusName` varchar(50) NOT NULL,
    PRIMARY KEY (`StatusID`),
    UNIQUE KEY `uq_order_status_name` (`StatusName`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Create the ShippingAddresses table (flattened for D2C: no country/state/city lookup tables)
CREATE TABLE `ShippingAddresses` (
    `ShippingAddressID` BIGINT NOT NULL AUTO_INCREMENT,
    `UserID` BIGINT NULL,
    `Country` VARCHAR(100) NOT NULL,
    `StateRegion` VARCHAR(100) NOT NULL,
    `City` VARCHAR(100) NOT NULL,
    `PostalCode` VARCHAR(20) NOT NULL,
    `Road` VARCHAR(255),
    `ApartmentNoOrName` VARCHAR(255),
    `RecipientName` VARCHAR(255) NULL,
    `PhoneNumber` VARCHAR(32) NULL,
    PRIMARY KEY (`ShippingAddressID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`),
    INDEX `idx_shipping_user` (`UserID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Orders` (Enhanced with payment tracking and order/coupon snapshot)
CREATE TABLE `Orders` (
    `OrderID` BIGINT NOT NULL AUTO_INCREMENT,
    `order_number` VARCHAR(50) UNIQUE COMMENT 'SUD-2024-00001',
    `PublicOrderRef` VARCHAR(48) NOT NULL COMMENT 'Immutable external ref: SUD-YYYYMMDD-SUFFIX',
    `UserID` BIGINT NOT NULL,
    `OrderDate` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `created_at` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `ShippingAddressID` BIGINT NOT NULL,
    `TotalAmount` DECIMAL(10,2) NULL COMMENT 'Legacy field, do not use; use *_minor columns instead',
    `StatusID` BIGINT NOT NULL,
    `payment_status` ENUM('pending', 'authorized', 'captured', 'failed', 'needs_review') DEFAULT 'pending',
    `payment_method` VARCHAR(50) NULL DEFAULT NULL,
    `currency` VARCHAR(3) DEFAULT 'INR',
    `updated_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `subtotal_minor` BIGINT NOT NULL,
    `items_total_minor_before_discount` BIGINT NULL DEFAULT NULL,
    `shipping_minor` BIGINT NULL DEFAULT 0,
    `shipping_charge_minor` BIGINT NULL DEFAULT NULL,
    `tax_total_minor` BIGINT NULL DEFAULT 0,
    `discount_total_minor` BIGINT NULL DEFAULT 0,
    `items_total_minor_after_discount` BIGINT NULL DEFAULT NULL,
    `grand_total_minor` BIGINT NOT NULL,
    `applied_coupon_id` BIGINT NULL DEFAULT NULL,
    `applied_coupon_code` VARCHAR(64) NULL DEFAULT NULL,
    `applied_discount_paise` INT NULL DEFAULT NULL,
    `refund_settlement_status` VARCHAR(32) NULL DEFAULT NULL COMMENT 'refund_pending|refund_processed|refund_failed|refund_not_applicable',
    `fulfillment_status` ENUM('not_created','booked','pickup_completed','in_transit','delivered','rto') NOT NULL DEFAULT 'not_created',
    PRIMARY KEY (`OrderID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`),
    FOREIGN KEY (`ShippingAddressID`) REFERENCES `ShippingAddresses`(`ShippingAddressID`),
    FOREIGN KEY (`StatusID`) REFERENCES `OrderStatus`(`StatusID`),
    UNIQUE KEY `uq_orders_public_order_ref` (`PublicOrderRef`),
    INDEX `idx_order_number` (`order_number`),
    INDEX `idx_payment_status` (`payment_status`),
    INDEX `idx_orders_date_status_user` (`OrderDate`, `StatusID`, `UserID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Sizes`
CREATE TABLE `Sizes` (
    `SizeID` bigint NOT NULL AUTO_INCREMENT,
    `SizeName` varchar(50) NOT NULL,
    PRIMARY KEY (`SizeID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `Sizes` (`SizeName`) VALUES
  ('Free Size'),
  ('XS'),
  ('S'),
  ('M'),
  ('L'),
  ('XL'),
  ('XXL'),
  ('3XL');

-- Table structure for table `Colors`
CREATE TABLE `Colors` (
    `ColorID` bigint NOT NULL AUTO_INCREMENT,
    `ColorName` varchar(50) NOT NULL,
    PRIMARY KEY (`ColorID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT IGNORE INTO `Colors` (`ColorName`) VALUES
  ('Red'),
  ('Maroon'),
  ('Pink'),
  ('Orange'),
  ('Yellow'),
  ('Green'),
  ('Olive'),
  ('Blue'),
  ('Navy'),
  ('Teal'),
  ('Purple'),
  ('Violet'),
  ('Magenta'),
  ('Brown'),
  ('Beige'),
  ('Cream'),
  ('Grey'),
  ('Black'),
  ('White'),
  ('Gold'),
  ('Silver');

-- Table structure for table `ProductVariants`
CREATE TABLE `ProductVariants` (
    `VariantID` bigint NOT NULL AUTO_INCREMENT,
    `ProductID` bigint NOT NULL,
    `SizeID` bigint DEFAULT NULL,
    `ColorID` bigint DEFAULT NULL,
    `AdditionalPrice` INT DEFAULT 0 COMMENT 'Additional price in paise over base product price',
    PRIMARY KEY (`VariantID`),
    FOREIGN KEY (`ProductID`) REFERENCES `Products`(`ProductID`),
    FOREIGN KEY (`SizeID`) REFERENCES `Sizes`(`SizeID`),
    FOREIGN KEY (`ColorID`) REFERENCES `Colors`(`ColorID`),
    UNIQUE KEY `uq_variant_combo` (`ProductID`, `SizeID`, `ColorID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `OrderDetails` (with line-level snapshot)
CREATE TABLE `OrderDetails` (
    `OrderDetailID` bigint NOT NULL AUTO_INCREMENT,
    `OrderID` bigint NOT NULL,
    `VariantID` bigint NOT NULL,
    `Quantity` bigint NOT NULL,
    `Price` decimal(10,2) NULL COMMENT 'Legacy field, do not use; use unit_price_minor instead',
    `line_total_minor` BIGINT NOT NULL DEFAULT 0 COMMENT 'Immutable line total captured at checkout',
    `unit_price_minor` INT NOT NULL,
    `discount_minor` INT NULL DEFAULT NULL,
    `tax_minor` INT NULL DEFAULT NULL,
    `sku` VARCHAR(255) NULL DEFAULT NULL,
    `title` VARCHAR(512) NULL DEFAULT NULL,
    `line_attrs` JSON NULL DEFAULT NULL,
    `item_status` VARCHAR(16) NOT NULL DEFAULT 'active',
    `cancelled_at` TIMESTAMP NULL,
    PRIMARY KEY (`OrderDetailID`),
    FOREIGN KEY (`OrderID`) REFERENCES `Orders`(`OrderID`),
    FOREIGN KEY (`VariantID`) REFERENCES `ProductVariants`(`VariantID`),
    INDEX `idx_order_details_order_id` (`OrderID`),
    INDEX `idx_order_details_variant` (`VariantID`),
    INDEX `idx_order_details_order_item_status` (`OrderID`, `item_status`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Reviews` (Enhanced with moderation)
-- Column review_status (not status) so SeaORM codegen generates a distinct enum (pending/approved/rejected).
-- After changing this file: add the same change as a migration, then run backend/start-dev.ps1 -Orm.
CREATE TABLE `Reviews` (
    `ReviewID` bigint NOT NULL AUTO_INCREMENT,
    `ProductID` bigint DEFAULT NULL,
    `UserID` bigint DEFAULT NULL,
    `Rating` TINYINT NOT NULL,
    `Comment` text,
    `review_status` ENUM('pending', 'approved', 'rejected') DEFAULT 'pending',
    `is_verified_purchase` BOOLEAN DEFAULT FALSE COMMENT 'Derived from order history; not user-controlled',
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`ReviewID`),
    FOREIGN KEY (`ProductID`) REFERENCES `Products`(`ProductID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`),
    INDEX `idx_product_review_status` (`ProductID`, `review_status`),
    INDEX `idx_reviews_user` (`UserID`),
    UNIQUE KEY `uq_reviews_user_product` (`UserID`, `ProductID`),
    CHECK (`Rating` BETWEEN 1 AND 5)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Cart` (Enhanced with session support)
CREATE TABLE `Cart` (
    `CartID` bigint NOT NULL AUTO_INCREMENT,
    `UserID` bigint NULL COMMENT 'NULL for guest carts',
    `session_id` VARCHAR(255) NULL COMMENT 'For guest checkout',
    `VariantID` bigint NOT NULL,
    `Quantity` bigint NOT NULL,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    `updated_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `abandoned_email_sent_at` TIMESTAMP NULL COMMENT 'P2: when set, do not send another abandoned-cart email',
    PRIMARY KEY (`CartID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`) ON DELETE CASCADE,
    FOREIGN KEY (`VariantID`) REFERENCES `ProductVariants`(`VariantID`),
    INDEX `idx_session` (`session_id`),
    UNIQUE KEY `uq_cart_user_variant` (`UserID`, `VariantID`),
    UNIQUE KEY `uq_cart_session_variant` (`session_id`, `VariantID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Wishlist`
CREATE TABLE `Wishlist` (
    `WishlistID` bigint NOT NULL AUTO_INCREMENT,
    `UserID` bigint DEFAULT NULL,
    `ProductID` bigint DEFAULT NULL,
    `DateAdded` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`WishlistID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`),
    FOREIGN KEY (`ProductID`) REFERENCES `Products`(`ProductID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `ProductImages` (one row per image; ordered by display_order)
CREATE TABLE `ProductImages` (
    `ImageID` bigint NOT NULL AUTO_INCREMENT,
    `ProductID` bigint NOT NULL,
    `display_order` int NOT NULL DEFAULT 0,
    `url` varchar(2048) NOT NULL COMMENT 'CDN URL for this image',
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`ImageID`),
    FOREIGN KEY (`ProductID`) REFERENCES `Products`(`ProductID`),
    INDEX `idx_product_order` (`ProductID`, `display_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Inventory` (Enhanced with reserved stock)
CREATE TABLE `Inventory` (
    `InventoryID` bigint NOT NULL AUTO_INCREMENT,
    `VariantID` bigint DEFAULT NULL,
    `QuantityAvailable` bigint DEFAULT NULL,
    `quantity_reserved` INT DEFAULT 0 COMMENT 'Reserved for pending orders',
    `ReorderLevel` bigint DEFAULT NULL,
    `updated_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`InventoryID`),
    FOREIGN KEY (`VariantID`) REFERENCES `ProductVariants`(`VariantID`),
    INDEX `idx_inventory_variant_id` (`VariantID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `ShippingMethods`
CREATE TABLE `ShippingMethods` (
    `MethodID` bigint NOT NULL AUTO_INCREMENT,
    `MethodName` varchar(255) DEFAULT NULL,
    `Cost` decimal(10,2) DEFAULT NULL,
    `EstimatedDeliveryTime` varchar(255) DEFAULT NULL,
    PRIMARY KEY (`MethodID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `Transactions`
CREATE TABLE `Transactions` (
    `TransactionID` bigint NOT NULL AUTO_INCREMENT,
    `UserID` bigint NOT NULL,
    `Amount` decimal(10,2) NOT NULL,
    `TransactionDate` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `Type` varchar(50) NOT NULL,
    PRIMARY KEY (`TransactionID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `NewsletterSubscribers`
CREATE TABLE `NewsletterSubscribers` (
    `SubscriberID` bigint NOT NULL AUTO_INCREMENT,
    `Email` varchar(255) NOT NULL UNIQUE,
    `SubscriptionDate` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `unsubscribed_at` TIMESTAMP NULL COMMENT 'P2: when set, do not send newsletters',
    PRIMARY KEY (`SubscriberID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `EventLogs`
CREATE TABLE `EventLogs` (
    `LogID` bigint NOT NULL AUTO_INCREMENT,
    `EventType` varchar(255) NOT NULL,
    `EventDescription` text,
    `UserID` bigint DEFAULT NULL,
    `EventTime` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`LogID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `UserActivity`
CREATE TABLE `UserActivity` (
    `ActivityID` bigint NOT NULL AUTO_INCREMENT,
    `UserID` bigint DEFAULT NULL,
    `ActivityType` varchar(255) NOT NULL,
    `ActivityTime` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `ActivityDetails` text,
    PRIMARY KEY (`ActivityID`),
    FOREIGN KEY (`UserID`) REFERENCES `Users`(`UserID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Table structure for table `InventoryLog` (P1: actor + before/after for admin audit)
CREATE TABLE `InventoryLog` (
    `LogID` bigint NOT NULL AUTO_INCREMENT,
    `VariantID` bigint NOT NULL,
    `ChangeQuantity` bigint NOT NULL,
    `LogTime` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `Reason` varchar(255) DEFAULT NULL,
    `actor_id` varchar(255) DEFAULT NULL COMMENT 'P1 admin audit: who changed',
    `quantity_before` bigint DEFAULT NULL COMMENT 'P1 admin audit',
    `quantity_after` bigint DEFAULT NULL COMMENT 'P1 admin audit',
    PRIMARY KEY (`LogID`),
    FOREIGN KEY (`VariantID`) REFERENCES `ProductVariants`(`VariantID`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- ============================================================================
-- PHASE 1: PRODUCTION TABLES (Sessions, Payments, Shipping)
-- ============================================================================

-- Sessions table for Redis-backed session management
CREATE TABLE `Sessions` (
    `session_id` VARCHAR(128) PRIMARY KEY,
    `user_id` BIGINT NULL,
    `data` JSON NOT NULL,
    `ip_address` VARCHAR(45),
    `last_activity` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `expires_at` TIMESTAMP NOT NULL,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`user_id`) REFERENCES `Users`(`UserID`) ON DELETE CASCADE,
    INDEX `idx_user` (`user_id`),
    INDEX `idx_expires` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Payment intents for Razorpay order tracking
CREATE TABLE `PaymentIntents` (
    `intent_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `razorpay_order_id` VARCHAR(100) UNIQUE NOT NULL,
    `order_id` BIGINT NULL,
    `active_order_id` BIGINT GENERATED ALWAYS AS (
      CASE
        WHEN `order_id` IS NOT NULL
         AND `status` IN ('pending', 'client_verified', 'needs_review')
        THEN `order_id`
        ELSE NULL
      END
    ) STORED,
    `user_id` BIGINT NULL,
    `amount_paise` INT NOT NULL,
    `currency` VARCHAR(3) DEFAULT 'INR',
    `status` ENUM('pending', 'processed', 'failed', 'needs_review', 'client_verified') NOT NULL DEFAULT 'pending',
    `razorpay_payment_id` VARCHAR(100) NULL,
    `metadata` JSON,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    `expires_at` TIMESTAMP NOT NULL,
    `gateway_fee_paise` INT NULL COMMENT 'P1 Settlement: fee from gateway if provided',
    `gateway_tax_paise` INT NULL COMMENT 'P1 Settlement: tax from gateway if provided',
    FOREIGN KEY (`order_id`) REFERENCES `Orders`(`OrderID`),
    FOREIGN KEY (`user_id`) REFERENCES `Users`(`UserID`),
    UNIQUE KEY `uq_razorpay_payment_id` (`razorpay_payment_id`),
    UNIQUE KEY `uq_payment_intents_active_order` (`active_order_id`),
    INDEX `idx_razorpay_order` (`razorpay_order_id`),
    INDEX `idx_status` (`status`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Shipments for Shiprocket tracking
CREATE TABLE `Shipments` (
    `shipment_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `order_id` BIGINT NOT NULL,
    `shiprocket_order_id` VARCHAR(100),
    `shiprocket_external_order_id` VARCHAR(100),
    `awb_code` VARCHAR(100),
    `carrier` VARCHAR(100),
    `selected_courier_id` BIGINT NULL,
    `selected_courier_name` VARCHAR(150) NULL,
    `quoted_shipping_cost` BIGINT NULL,
    `quoted_shipping_quote_payload` JSON NULL,
    `shiprocket_status_id` INT NULL COMMENT 'Shiprocket shipment_status_id',
    `shiprocket_status_label` VARCHAR(128) NULL COMMENT 'Shiprocket status label (API or mapped)',
    `shipment_status` ENUM(
        'pending',
        'awb_assigned',
        'label_generated',
        'manifest_generated',
        'pickup_scheduled',
        'picked_up',
        'in_transit',
        'out_for_delivery',
        'delivered',
        'rto_initiated',
        'rto_delivered',
        'cancelled',
        'lost',
        'delayed',
        'failed'
    ) NOT NULL DEFAULT 'pending',
    `tracking_events` JSON,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    `delivered_at` TIMESTAMP NULL,
    `pickup_scheduled_for` TIMESTAMP NULL,
    `logistics_status` VARCHAR(64) NULL,
    `can_customer_cancel` TINYINT(1) NOT NULL DEFAULT 1,
    `razorpay_refund_id` VARCHAR(100) NULL,
    `refund_status` VARCHAR(32) NULL,
    `refund_initiated_at` TIMESTAMP NULL,
    FOREIGN KEY (`order_id`) REFERENCES `Orders`(`OrderID`),
    INDEX `idx_order` (`order_id`),
    INDEX `idx_awb` (`awb_code`),
    INDEX `idx_shipments_external_order` (`shiprocket_external_order_id`),
    INDEX `idx_shipments_cancelable` (`can_customer_cancel`, `logistics_status`),
    UNIQUE KEY `uq_shipments_refund_id` (`razorpay_refund_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Coupons for discount codes
CREATE TABLE `Coupons` (
    `coupon_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `code` VARCHAR(50) UNIQUE NOT NULL,
    `discount_type` ENUM('percentage', 'fixed_amount') NOT NULL,
    `discount_value` INT NOT NULL,
    `min_order_value_paise` INT DEFAULT 0,
    `max_discount_paise` INT NULL COMMENT 'Percentage coupons only: the most one order can save',
    `usage_limit` INT NULL,
    `usage_count` INT DEFAULT 0,
    `max_uses_per_customer` INT NULL COMMENT 'If set, each user may use this coupon at most this many times',
    `first_order_only` TINYINT(1) NOT NULL DEFAULT 0 COMMENT '1 = only accounts with no earlier order',
    `min_delivered_orders` INT NULL COMMENT 'If set, only accounts with at least this many delivered orders',
    `coupon_status` ENUM('active', 'inactive') DEFAULT 'active',
    `starts_at` TIMESTAMP NOT NULL,
    `ends_at` TIMESTAMP NULL,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    INDEX `idx_code` (`code`, `coupon_status`),
    INDEX `idx_coupons_code_ends_at` (`code`, `ends_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- P1 Coupons & promotions: per-customer redemption tracking (recorded on verified payment).
CREATE TABLE `CouponRedemptions` (
    `redemption_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `coupon_id` BIGINT NOT NULL,
    `user_id` BIGINT NOT NULL,
    `order_id` BIGINT NOT NULL,
    `redeemed_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`coupon_id`) REFERENCES `Coupons`(`coupon_id`),
    FOREIGN KEY (`user_id`) REFERENCES `Users`(`UserID`),
    FOREIGN KEY (`order_id`) REFERENCES `Orders`(`OrderID`),
    UNIQUE KEY `uq_coupon_redemption_coupon_order` (`coupon_id`, `order_id`),
    INDEX `idx_coupon_user` (`coupon_id`, `user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- P1 Coupons & promotions: allowlist/denylist product or category applicability.
CREATE TABLE `CouponScope` (
    `id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `coupon_id` BIGINT NOT NULL,
    `scope_type` ENUM('product', 'category') NOT NULL,
    `scope_id` BIGINT NOT NULL,
    `is_allowlist` TINYINT(1) NOT NULL COMMENT '1=allow (cart must match at least one), 0=deny (cart must not match any)',
    UNIQUE KEY `uq_coupon_scope` (`coupon_id`, `scope_type`, `scope_id`),
    FOREIGN KEY (`coupon_id`) REFERENCES `Coupons`(`coupon_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- P1 Payments & refunds: refund records (gateway_refund_id unique for idempotency).
CREATE TABLE `Refunds` (
    `refund_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `order_id` BIGINT NOT NULL,
    `gateway_refund_id` VARCHAR(100) UNIQUE NOT NULL COMMENT 'Idempotency: same id returns same refund',
    `amount_paise` INT NOT NULL,
    `currency` VARCHAR(3) DEFAULT 'INR',
    `status` ENUM('pending', 'processed', 'failed', 'needs_review', 'client_verified') DEFAULT 'pending',
    `line_items_refunded` JSON NULL COMMENT 'Optional: [{order_detail_id, quantity_refunded, amount_paise}]',
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`order_id`) REFERENCES `Orders`(`OrderID`),
    INDEX `idx_refunds_order` (`order_id`),
    INDEX `idx_refunds_gateway` (`gateway_refund_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Order events for state machine audit trail
CREATE TABLE `OrderEvents` (
    `event_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `order_id` BIGINT NOT NULL,
    `event_type` VARCHAR(50) NOT NULL,
    `from_status` VARCHAR(50),
    `to_status` VARCHAR(50),
    `actor_type` ENUM('customer', 'admin', 'system') NOT NULL,
    `message` TEXT,
    `created_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`order_id`) REFERENCES `Orders`(`OrderID`),
    INDEX `idx_order` (`order_id`, `created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Webhook events for idempotent webhook processing (webhook_id unique per provider)
CREATE TABLE `WebhookEvents` (
    `event_id` BIGINT PRIMARY KEY AUTO_INCREMENT,
    `provider` VARCHAR(50) NOT NULL,
    `event_type` VARCHAR(100) NOT NULL,
    `webhook_id` VARCHAR(255) NOT NULL,
    `provider_event_id` VARCHAR(255) NULL UNIQUE COMMENT 'e.g. x-razorpay-event-id for replay protection',
    `payload` JSON NOT NULL,
    `status` ENUM('pending', 'processed', 'failed', 'needs_review', 'client_verified') DEFAULT 'pending',
    `received_at` TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY `uq_webhook_provider_id` (`provider`, `webhook_id`),
    INDEX `idx_webhook_id` (`webhook_id`),
    INDEX `idx_status` (`status`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Idempotency keys for durable place_order / capture_payment
CREATE TABLE `IdempotencyKeys` (
    `id` BIGINT NOT NULL AUTO_INCREMENT,
    `scope` VARCHAR(255) NOT NULL,
    `key` VARCHAR(255) NOT NULL,
    `request_hash` VARCHAR(255) NOT NULL,
    `response_ref` VARCHAR(255) NULL DEFAULT NULL,
    `status` ENUM('pending', 'processed', 'failed', 'needs_review', 'client_verified') NOT NULL,
    `created_at` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `expires_at` TIMESTAMP NOT NULL,
    PRIMARY KEY (`id`),
    UNIQUE INDEX `idx_idempotency_scope_key` (`scope`, `key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- P2 Security: audit log for secrets rotation and other security events
CREATE TABLE `SecurityAuditLog` (
    `id` BIGINT NOT NULL AUTO_INCREMENT,
    `event_type` VARCHAR(100) NOT NULL COMMENT 'e.g. secrets_rotation, config_reload',
    `details` TEXT NULL,
    `created_at` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    INDEX `idx_security_audit_created` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- P1 Outbox for transactional notifications (emails/SMS); worker publishes pending idempotently
CREATE TABLE `OutboxEvents` (
    `event_id` BIGINT NOT NULL AUTO_INCREMENT,
    `event_type` VARCHAR(50) NOT NULL COMMENT 'OrderPlaced, PaymentCaptured, Shipped, Delivered, Refunded',
    `aggregate_type` VARCHAR(50) NOT NULL DEFAULT 'order',
    `aggregate_id` VARCHAR(255) NOT NULL,
    `payload` JSON NOT NULL,
    `status` ENUM('pending', 'processed', 'failed', 'needs_review', 'client_verified') NOT NULL DEFAULT 'pending' COMMENT 'processed = published for delivery',
    `created_at` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `published_at` TIMESTAMP NULL,
    PRIMARY KEY (`event_id`),
    INDEX `idx_outbox_status` (`status`),
    INDEX `idx_outbox_created` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- ============================================================================
-- DEFAULT DATA
-- ============================================================================

-- P1 Data model: FK from Orders to coupons (coupons table created after Orders)
ALTER TABLE `Orders`
  ADD CONSTRAINT `fk_orders_applied_coupon`
  FOREIGN KEY (`applied_coupon_id`) REFERENCES `Coupons`(`coupon_id`);

-- Insert default order statuses
INSERT INTO `OrderStatus` (`StatusName`) VALUES
('active_sale'),
('pending'),
('confirmed'),
('processing'),
('shipped'),
('delivered'),
('cancelled'),
('partially_cancelled'),
('cancel_pending_logistics'),
('refunded'),
('needs_review')
ON DUPLICATE KEY UPDATE StatusName = VALUES(StatusName);

SET FOREIGN_KEY_CHECKS = 1;
