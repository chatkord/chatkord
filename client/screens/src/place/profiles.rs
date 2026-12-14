//! What the server tells of a member beyond the people list (their profile) and this account's private notes on
//! members, each read at the edge and kept per server.

use super::*;
use proto::rules::{MAX_BIO_CHARS, MAX_NOTE_CHARS, MAX_PRONOUNS_CHARS, lines_shape, text_shape};
use std::collections::HashMap;

/// A member's profile as the card shows it, read from the server's answer at the edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberProfile {
    /// What they wrote about themselves; none for none.
    pub bio: Option<String>,
    /// Their pronouns; none for none.
    pub pronouns: Option<String>,
    /// Their banner; none for none, or one out of shape.
    pub banner: Option<Banner>,
    /// When they joined, in seconds since the epoch by the server's clock; none from a server that does not say.
    pub member_since: Option<i64>,
}

/// A banner's file and its kept size, known before it is fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banner {
    /// The file's id.
    pub file: FileId,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
}

impl MemberProfile {
    /// The profile the wire states: a value out of shape is a server not keeping the protocol, and is left out.
    pub fn of(profile: &proto::chatkord_v1::Profile) -> MemberProfile {
        let bio = profile.bio.as_deref().and_then(|text| lines_shape(text, MAX_BIO_CHARS).ok()).map(str::to_owned);
        let pronouns =
            profile.pronouns.as_deref().and_then(|text| text_shape(text, MAX_PRONOUNS_CHARS).ok()).map(str::to_owned);
        let banner = profile.banner.as_deref().and_then(|text| FileId::parse(text).ok()).and_then(|file| {
            (profile.banner_width > 0 && profile.banner_height > 0).then_some(Banner {
                file,
                width: profile.banner_width,
                height: profile.banner_height,
            })
        });
        MemberProfile { bio, pronouns, banner, member_since: profile.member_since }
    }
}

/// Where reading a member's profile stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileState {
    /// Asked, not answered.
    Loading,
    /// Read.
    Shown(MemberProfile),
    /// The server did not give it.
    Failed(LinkError),
}

/// Every profile read on one server, and this account's notes on its members.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles {
    read: HashMap<MemberId, ProfileState>,
    notes: HashMap<MemberId, String>,
}

impl Profiles {
    /// `user`'s profile is about to be asked: it reads as loading unless it is shown already. Whether to ask.
    pub fn asking(&mut self, user: &MemberId) -> bool {
        if matches!(self.read.get(user), Some(ProfileState::Shown(_))) {
            return false;
        }
        self.read.insert(user.clone(), ProfileState::Loading);
        true
    }

    /// The server's answer about `user`: shown or failed, and this account's note on them as the answer holds it.
    /// Answers the banner to fetch, if any.
    pub fn answered(
        &mut self,
        user: MemberId,
        answer: Result<proto::chatkord_v1::Profile, LinkError>,
    ) -> Option<Banner> {
        match answer {
            Ok(profile) => {
                self.noted(user.clone(), profile.note.as_deref());
                let read = MemberProfile::of(&profile);
                let banner = read.banner;
                self.read.insert(user, ProfileState::Shown(read));
                banner
            }
            Err(failed) => {
                self.read.insert(user, ProfileState::Failed(failed));
                None
            }
        }
    }

    /// This account's note on `user` is now `note`; none for cleared, or one out of shape.
    pub fn noted(&mut self, user: MemberId, note: Option<&str>) {
        let kept = note.and_then(|text| lines_shape(text, MAX_NOTE_CHARS).ok()).map(str::to_owned);
        match kept {
            Some(text) => {
                self.notes.insert(user, text);
            }
            None => {
                self.notes.remove(&user);
            }
        }
    }

    /// Where reading `user`'s profile stands; none before it was asked.
    pub fn state(&self, user: &MemberId) -> Option<&ProfileState> {
        self.read.get(user)
    }

    /// This account's note on `user`.
    pub fn note(&self, user: &MemberId) -> Option<&str> {
        self.notes.get(user).map(String::as_str)
    }
}

impl Place {
    /// Where reading `user`'s profile stands; none before it was asked.
    pub fn profile(&self, user: &MemberId) -> Option<&ProfileState> {
        self.profiles.state(user)
    }

    /// This account's note on `user`.
    pub fn note_on(&self, user: &MemberId) -> Option<&str> {
        self.profiles.note(user)
    }

    /// `user`'s profile is asked for, unless it is read: what to ask.
    pub(crate) fn ask_profile(&mut self, user: &MemberId) -> Option<Ask> {
        self.profiles.asking(user).then(|| ops::profile_of(user))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::member;

    const OWL: FileId = FileId::from_bytes([7; FileId::LEN]);

    fn wire(banner: Option<&str>, width: u32, height: u32) -> proto::chatkord_v1::Profile {
        proto::chatkord_v1::Profile {
            bio: Some("  hello\nthere ".into()),
            pronouns: Some("they/them".into()),
            banner: banner.map(str::to_owned),
            banner_width: width,
            banner_height: height,
            ..Default::default()
        }
    }

    #[test]
    fn a_profile_is_read_at_the_edge_and_a_banner_without_a_size_or_out_of_shape_is_left_out() {
        let owl = OWL.to_string();
        let read = MemberProfile::of(&wire(Some(&owl), 680, 240));
        assert_eq!(read.bio.as_deref(), Some("hello\nthere"));
        assert_eq!(read.banner, Some(Banner { file: OWL, width: 680, height: 240 }));
        assert_eq!(MemberProfile::of(&wire(Some(&owl), 0, 240)).banner, None);
        assert_eq!(MemberProfile::of(&wire(Some("not a file"), 680, 240)).banner, None);
        let long = proto::chatkord_v1::Profile { bio: Some("x".repeat(MAX_BIO_CHARS + 1)), ..Default::default() };
        assert_eq!(MemberProfile::of(&long).bio, None, "refused, never cut");
    }

    #[test]
    fn a_profile_is_asked_until_it_is_shown_and_its_note_follows_the_answer() {
        let mut profiles = Profiles::default();
        let bo = member("bo");
        assert!(profiles.asking(&bo));
        assert_eq!(profiles.state(&bo), Some(&ProfileState::Loading));
        let with_note = proto::chatkord_v1::Profile { note: Some(" met in the lobby ".into()), ..Default::default() };
        assert_eq!(profiles.answered(bo.clone(), Ok(with_note)), None);
        assert_eq!(profiles.note(&bo), Some("met in the lobby"));
        assert!(!profiles.asking(&bo), "shown stays");
        profiles.answered(bo.clone(), Ok(proto::chatkord_v1::Profile::default()));
        assert_eq!(profiles.note(&bo), None, "an answer with none clears it");
    }
}
