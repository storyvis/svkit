//! ACL permission flags for StoryVis, shared between frontend (wasm) and backend.
//!
//! [`AclFlags`] is the in-memory representation of the `acl.acl_flags` BIGINT
//! column. The bit values mirror the `acl_*()` SQL functions defined in the
//! `..._create_acl_flags` migration — the two MUST stay in sync; the unit tests
//! below assert the numeric values match the SQL constants.
//!
//! Layout (2 bits reserved after each triad for future expansion):
//! ```text
//!   PUBLIC : bits 0-5      GROUP : bits 8-13      USER : bits 16-21
//!   RESOURCE_OWN : bit 32
//! ```
//!
//! Features:
//! - `serde`  — Serialize/Deserialize as a raw `i64` (matches the DB column).
//! - `diesel` — `ToSql`/`FromSql` for Postgres `BigInt` (backend only).

use bitflags::bitflags;

#[cfg(feature = "diesel")]
use diesel::{
    AsExpression, FromSqlRow,
    backend::Backend,
    deserialize::{self, FromSql},
    pg::Pg,
    serialize::{self, IsNull, Output, ToSql},
    sql_types::BigInt,
};

bitflags! {
    /// Permission bits stored in `acl.acl_flags`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[cfg_attr(feature = "diesel", derive(AsExpression, FromSqlRow))]
    #[cfg_attr(feature = "diesel", diesel(sql_type = BigInt))]
    pub struct AclFlags: i64 {
        // ─── PUBLIC (bits 0-5) ───────────────────────────────────────────────
        const PUBLIC_SHARE   = 1 << 0;
        const PUBLIC_WRITE   = 1 << 1;
        const PUBLIC_READ    = 1 << 2;
        const PUBLIC_DELETE  = 1 << 3;
        const PUBLIC_COMMENT = 1 << 4;
        const PUBLIC_LOCK    = 1 << 5;
        // bits 6, 7 reserved

        // ─── GROUP (bits 8-13) ───────────────────────────────────────────────
        const GROUP_SHARE   = 1 << 8;
        const GROUP_WRITE   = 1 << 9;
        const GROUP_READ    = 1 << 10;
        const GROUP_DELETE  = 1 << 11;
        const GROUP_COMMENT = 1 << 12;
        const GROUP_LOCK    = 1 << 13;
        // bits 14, 15 reserved

        // ─── USER (bits 16-21) ───────────────────────────────────────────────
        const USER_SHARE   = 1 << 16;
        const USER_WRITE   = 1 << 17;
        const USER_READ    = 1 << 18;
        const USER_DELETE  = 1 << 19;
        const USER_COMMENT = 1 << 20;
        const USER_LOCK    = 1 << 21;
        // bits 22, 23 reserved

        // ─── Ownership (bit 32) ──────────────────────────────────────────────
        const RESOURCE_OWN = 1 << 32;

        // ─── Combined masks (mirror acl_*_mask() SQL functions) ──────────────
        const PUBLIC_MASK = Self::PUBLIC_SHARE.bits()
            | Self::PUBLIC_WRITE.bits()
            | Self::PUBLIC_READ.bits()
            | Self::PUBLIC_DELETE.bits()
            | Self::PUBLIC_COMMENT.bits()
            | Self::PUBLIC_LOCK.bits();
        const GROUP_MASK = Self::GROUP_SHARE.bits()
            | Self::GROUP_WRITE.bits()
            | Self::GROUP_READ.bits()
            | Self::GROUP_DELETE.bits()
            | Self::GROUP_COMMENT.bits()
            | Self::GROUP_LOCK.bits();
        const USER_MASK = Self::USER_SHARE.bits()
            | Self::USER_WRITE.bits()
            | Self::USER_READ.bits()
            | Self::USER_DELETE.bits()
            | Self::USER_COMMENT.bits()
            | Self::USER_LOCK.bits();
    }
}

impl AclFlags {
    /// Bitmask of every defined bit — mirrors `acl_valid_mask()` and the
    /// `acl_flags_defined_bits` CHECK constraint (value `4299112255`).
    pub const VALID_MASK: AclFlags = AclFlags::all();
}

// ─── serde: serialize as the raw i64 (matches the DB column) ─────────────────
#[cfg(feature = "serde")]
impl serde::Serialize for AclFlags {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.bits())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for AclFlags {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // `from_bits_retain` keeps the raw value losslessly; the DB CHECK
        // constraint is the authority on which bits are valid.
        Ok(AclFlags::from_bits_retain(i64::deserialize(deserializer)?))
    }
}

// ─── diesel: Postgres BigInt <-> AclFlags (mirrors svid's newtype pattern) ───
#[cfg(feature = "diesel")]
impl ToSql<BigInt, Pg> for AclFlags {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> serialize::Result {
        use std::io::Write;
        out.write_all(&self.bits().to_be_bytes())?;
        Ok(IsNull::No)
    }
}

#[cfg(feature = "diesel")]
impl FromSql<BigInt, Pg> for AclFlags {
    fn from_sql(bytes: <Pg as Backend>::RawValue<'_>) -> deserialize::Result<Self> {
        let raw = <i64 as FromSql<BigInt, Pg>>::from_sql(bytes)?;
        Ok(AclFlags::from_bits_retain(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numeric value of every flag must equal the corresponding `acl_*()`
    /// SQL function. If this breaks, the migration and crate have diverged.
    #[test]
    fn bit_values_match_sql() {
        // PUBLIC
        assert_eq!(AclFlags::PUBLIC_SHARE.bits(), 1);
        assert_eq!(AclFlags::PUBLIC_WRITE.bits(), 2);
        assert_eq!(AclFlags::PUBLIC_READ.bits(), 4);
        assert_eq!(AclFlags::PUBLIC_DELETE.bits(), 8);
        assert_eq!(AclFlags::PUBLIC_COMMENT.bits(), 16);
        assert_eq!(AclFlags::PUBLIC_LOCK.bits(), 32);
        // GROUP
        assert_eq!(AclFlags::GROUP_SHARE.bits(), 256);
        assert_eq!(AclFlags::GROUP_WRITE.bits(), 512);
        assert_eq!(AclFlags::GROUP_READ.bits(), 1024);
        assert_eq!(AclFlags::GROUP_DELETE.bits(), 2048);
        assert_eq!(AclFlags::GROUP_COMMENT.bits(), 4096);
        assert_eq!(AclFlags::GROUP_LOCK.bits(), 8192);
        // USER
        assert_eq!(AclFlags::USER_SHARE.bits(), 65536);
        assert_eq!(AclFlags::USER_WRITE.bits(), 131072);
        assert_eq!(AclFlags::USER_READ.bits(), 262144);
        assert_eq!(AclFlags::USER_DELETE.bits(), 524288);
        assert_eq!(AclFlags::USER_COMMENT.bits(), 1048576);
        assert_eq!(AclFlags::USER_LOCK.bits(), 2097152);
        // Ownership
        assert_eq!(AclFlags::RESOURCE_OWN.bits(), 4294967296);
    }

    #[test]
    fn masks_match_sql() {
        assert_eq!(AclFlags::PUBLIC_MASK.bits(), 63);
        assert_eq!(AclFlags::GROUP_MASK.bits(), 16128);
        assert_eq!(AclFlags::USER_MASK.bits(), 4128768);
        // Must equal the literal in the acl_flags_defined_bits CHECK constraint.
        assert_eq!(AclFlags::VALID_MASK.bits(), 4299112255);
    }

    /// `drive_resolve_acl` normalizes a group grant into the user triad with
    /// `((flags & 16128) << 8)`. That is only correct because the GROUP triad
    /// (bits 8-13) maps to the USER triad (bits 16-21) by a uniform +8 shift.
    /// Lock that invariant here so the SQL and the flag layout can't silently
    /// diverge: every GROUP_* bit, shifted left by 8, must equal its USER_* peer,
    /// and GROUP_MASK << 8 must equal USER_MASK.
    #[test]
    fn group_triad_shifts_to_user_triad() {
        let pairs = [
            (AclFlags::GROUP_SHARE, AclFlags::USER_SHARE),
            (AclFlags::GROUP_WRITE, AclFlags::USER_WRITE),
            (AclFlags::GROUP_READ, AclFlags::USER_READ),
            (AclFlags::GROUP_DELETE, AclFlags::USER_DELETE),
            (AclFlags::GROUP_COMMENT, AclFlags::USER_COMMENT),
            (AclFlags::GROUP_LOCK, AclFlags::USER_LOCK),
        ];
        for (group_bit, user_bit) in pairs {
            assert_eq!(
                group_bit.bits() << 8,
                user_bit.bits(),
                "GROUP bit {group_bit:?} << 8 must equal USER bit {user_bit:?}"
            );
        }
        // Whole-triad form used verbatim by the SQL: (flags & 16128) << 8.
        assert_eq!(AclFlags::GROUP_MASK.bits() << 8, AclFlags::USER_MASK.bits());
    }

    /// GROUP bits sit exactly 8 below the matching USER bits, and PUBLIC 8 below
    /// GROUP. A group-membership fix relies on deriving one triad from another by
    /// this shift, so pin it as an explicit invariant: if the layout ever moves,
    /// this test — not that fix — is where it surfaces.
    #[test]
    fn group_is_user_minus_eight_and_public_is_group_minus_eight() {
        let pairs = [
            (
                AclFlags::USER_SHARE,
                AclFlags::GROUP_SHARE,
                AclFlags::PUBLIC_SHARE,
            ),
            (
                AclFlags::USER_WRITE,
                AclFlags::GROUP_WRITE,
                AclFlags::PUBLIC_WRITE,
            ),
            (
                AclFlags::USER_READ,
                AclFlags::GROUP_READ,
                AclFlags::PUBLIC_READ,
            ),
            (
                AclFlags::USER_DELETE,
                AclFlags::GROUP_DELETE,
                AclFlags::PUBLIC_DELETE,
            ),
            (
                AclFlags::USER_COMMENT,
                AclFlags::GROUP_COMMENT,
                AclFlags::PUBLIC_COMMENT,
            ),
            (
                AclFlags::USER_LOCK,
                AclFlags::GROUP_LOCK,
                AclFlags::PUBLIC_LOCK,
            ),
        ];
        for (user, group, public) in pairs {
            assert_eq!(
                user.bits() >> 8,
                group.bits(),
                "USER>>8 must equal GROUP for {user:?}"
            );
            assert_eq!(
                group.bits() >> 8,
                public.bits(),
                "GROUP>>8 must equal PUBLIC for {group:?}"
            );
        }
        // And the whole triad shifts as one.
        assert_eq!(AclFlags::USER_MASK.bits() >> 8, AclFlags::GROUP_MASK.bits());
        assert_eq!(
            AclFlags::GROUP_MASK.bits() >> 8,
            AclFlags::PUBLIC_MASK.bits()
        );
    }

    /// The reserved bits (6, 7, 14, 15, 22, 23) must be zero in every mask and in
    /// VALID_MASK — a stray one there would fail the DB CHECK constraint on write.
    #[test]
    fn reserved_bits_are_never_set() {
        let reserved: i64 = (1 << 6) | (1 << 7) | (1 << 14) | (1 << 15) | (1 << 22) | (1 << 23);
        assert_eq!(AclFlags::VALID_MASK.bits() & reserved, 0);
        assert_eq!(AclFlags::PUBLIC_MASK.bits() & reserved, 0);
        assert_eq!(AclFlags::GROUP_MASK.bits() & reserved, 0);
        assert_eq!(AclFlags::USER_MASK.bits() & reserved, 0);
        // VALID_MASK is exactly the three triads plus ownership, nothing else.
        let expected = AclFlags::PUBLIC_MASK.bits()
            | AclFlags::GROUP_MASK.bits()
            | AclFlags::USER_MASK.bits()
            | AclFlags::RESOURCE_OWN.bits();
        assert_eq!(AclFlags::VALID_MASK.bits(), expected);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_round_trips_as_a_raw_i64() {
        // Serializes as the bare integer, not a struct or bit-name list — the DB
        // column is a BIGINT and the wire format must match it.
        let f = AclFlags::USER_READ | AclFlags::USER_WRITE | AclFlags::RESOURCE_OWN;
        let json = serde_json::to_string(&f).unwrap();
        assert_eq!(json, f.bits().to_string());
        let back: AclFlags = serde_json::from_str(&json).unwrap();
        assert_eq!(back, f);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_retains_unknown_bits_losslessly() {
        // A value carrying a bit this crate does not name (e.g. a reserved bit a
        // newer writer set) must survive the round trip untouched: the DB CHECK
        // constraint, not `from_bits`, is the authority on validity, so dropping
        // bits here would silently corrupt an ACL on read-modify-write.
        let raw: i64 = AclFlags::USER_READ.bits() | (1 << 7); // bit 7 is reserved
        let f: AclFlags = serde_json::from_str(&raw.to_string()).unwrap();
        assert_eq!(f.bits(), raw, "unknown bit must be preserved");
        assert!(f.contains(AclFlags::USER_READ));
        // And it re-serializes to the same raw value.
        assert_eq!(serde_json::to_string(&f).unwrap(), raw.to_string());
    }
}
