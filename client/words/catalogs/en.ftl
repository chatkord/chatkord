### Every sentence the window says to a person, in English: the catalog every other language translates.
### A message without a value is a `Phrase`, which may name a control and so is plain text no longer than a label in
### every catalog, or, where its comment begins `Text:`, a `Text`, shown only as text and as long as a language needs;
### one with values is a method on `Words`. `build.rs` generates them.
### A sentence a server wrote is its own and is not here.

# This catalog's language in its own name, which Settings › Appearance lists it by.
language-name = English
saved-sign-in-expired = The saved sign-in has expired; enter your password.
# The server did not answer while a saved sign-in was being offered, so nothing about that
# sign-in is thrown away: the words say the server, not the person, and `TryAgain` is what
# they can do next.
saved-sign-in-held = That server did not answer; your saved sign-in is kept, so nothing was lost.
keyring-unavailable = The system keyring is not available, so you will be asked for your password next time.
# Text: a forget or a sign-out the keyring would not carry out.
token-left = The system keyring could not be used, so this server's saved sign-in is still on this computer.
username-label = Username
password-label = Password
show-password = Show password
hide-password = Hide password
sign-in-action = Sign in
# Beside an address reached without encryption, in the warning color; an encrypted one has no word.
route-plain = not encrypted
no-channels-yet = No channels yet.
try-again = Try again
leave-call = Leave
back-to-channels = Back to the channels
back-to = Back to { $place }
joining-call = Joining the call.
# The call button's action while the microphone is on.
mute-mic = Mute
# The same while it is off.
unmute-mic = Unmute
# The call button's action while hearing.
deafen-self = Deafen
# The same while deafened.
undeafen-self = Undeafen
# The call buttons' name for leaving.
leave-the-call = Leave the call
# The arrow beside mute, which opens the lists of microphones and speakers.
device-menu = Microphone and speaker
# The two lists' headings in that menu.
microphone = Microphone
speaker = Speaker
# The first row of each list, which follows the system's choice.
system-default = Default
# Takes the seat in a call back from another device.
switch-here = Switch to this device
# What a screen reader says after this account's own name.
you-are = you
# Beside this account in a channel it is in on another device.
other-device = other device
# Under the title of a call whose channel was deleted.
deleted-body = You left the call when the channel was deleted.
# A call the window could not keep up with, ended.
fell-behind = The window fell behind, so you left the call.
# The share panel's and Settings' rows: their names, a ceiling's hint, and the choice the rules make.
share-resolution = Resolution
share-frame-rate = Frame rate
share-bitrate = Bitrate
# The share panel's Bitrate row: its heading, its custom rate's slider and field for a screen reader, and the note under
# that field: the ceiling, or why the rate typed is none.
share-bitrate-heading = Bitrate (Mbit/s)
share-rate-label = Most the share sends, in Mbit/s
# The unit after the custom rate's field.
share-rate-unit = Mbit/s
share-rate-at-most = At most { $rate } Mbit/s; less when the screen or your connection needs less.
share-rate-out-of-range = Pick a rate from { $least } to { $most } Mbit/s, in steps of { $step }.
share-codec = Codec
automatic = Automatic
# The share's own size, the first resolution.
source = Source
# The call button that sends this device's screen.
share-screen = Share
# The same while sharing.
stop-sharing = Stop sharing
# Why the share button is dimmed on a device with nothing to encode a screen.
cant-share-no-encoder = This device can't share: its graphics card has no video encoder Chatkord can use.
# Why it is dimmed for an account whose roles do not allow it.
cant-share-not-allowed = You can't share on this server.
turn-on-camera = Turn on camera
stop-camera = Stop camera
cant-camera-not-allowed = You can't use the camera on this server.
# The share panel's and Settings' sound switches, with their hints.
share-screen-sound = Share system sound with a whole screen
share-screen-sound-hint = Never Chatkord's own.
share-window-sound = Share the app's sound with a window
# One's own share's popover: what its sound is.
sound-everything = Sound: every app except Chatkord
sound-off = Sound: off
sound-not-found = No sound found for this window
pick-sound-app = Pick the app whose sound to share:
sound-own = No sound: Chatkord's own is never shared
# The share panel's one action: the desktop's own picker, or ours.
choose-screen = Choose a screen or window…
# Our own picker (Windows): its title, its two tabs and its action.
choose-what-to-share = Choose what to share
pick-screens = Screens
pick-applications = Applications
share-this = Share
# On a shared screen: the size, the rate and how it is drawn.
about-picture = About this picture
# On a card: it fills the stage.
pin-screen = Pin
# On a pinned screen: back to its card.
unpin-screen = Unpin
# On the card of a share or a camera: it stops arriving here until it is resumed.
pause-stream = Pause
# On the card of one paused: it plays again.
resume-stream = Resume
# The badge on a card whose picture was paused.
paused = Paused
# In the popover about one's own stream or camera while nobody watches it, under its size.
not-sending-note = Not sending: no viewers.
# Under a pinned card: the strip of the other cards is put away, or shown again.
hide-strip = Hide people
show-strip = Show people
# On the floating card that keeps a pinned screen playing while its call is out of view.
go-to-call = Go to the call
reset-position = Reset position
# On a watched screen's card: it fills the whole display.
full-screen = Full screen
# Over a full screen: back to the window.
leave-full-screen = Leave full screen
# On a watched screen's card: it plays in a window of its own, kept above the others where the system allows it.
picture-in-picture = Picture in picture
# On the card of a screen in its own window: it plays in its card again.
close-picture-in-picture = Close picture in picture
# Over a full screen, at its top, until the pointer rests.
press-esc-to-leave = Press Esc to leave full screen
# On a watched screen shown large: the wheel zooms it and a drag moves it, or it goes back to the whole picture.
zoom-picture = Zoom
stop-zooming = Stop zooming
# The name on this account's own screen's card.
your-screen = Your stream
# On that card while its first picture is awaited.
share-starting = Starting your share…
# On that card, where this device cannot show what it sends.
own-screen-unshown = Your stream can't be shown on this device.
# A warning in the call: the share's encoder failed and another took over.
share-now-on-processor = Your stream's encoder stopped; the processor encodes it now.
share-now-on-another-encoder = Your stream's encoder stopped; another one encodes it now.
# A warning in the call: the decoder of a screen this viewer watches failed and another took over.
watched-now-on-processor = The decoder of { $name }'s stream stopped; the processor decodes it now.
watched-now-on-another-decoder = The decoder of { $name }'s stream stopped; another one decodes it now.
# In that popover: how the picture is decoded, with the interface after it, or that it fell back to software.
hardware-decoded = Hardware decoded
software-decoded = Software decoded
# In the popover about this account's own screen, with the interface after it, and under the share panel's codec row:
# how the screen is encoded.
hardware-encoded = Hardware encoded
software-encoded = Software encoded
# After a hardware path whose encoder nobody has tested with Chatkord (NVENC, Quick Sync): "Hardware encoded, untested".
untested = untested
# The same popover while the connection keeps the encoder below what the picture is allowed for a few seconds.
held-back = Held back by your connection
# The action of a notice that a share stopped.
share-again = Share again
# The notice when the server ended a share because the account's roles no longer allow one.
share-denied = You can't share on this server anymore, so your share stopped.
camera-not-allowed = You can't use your camera on this server anymore, so it was turned off.
# The heading of the share panel.
share-to-call = Share
# On a shared screen's card while its first picture is awaited.
share-waiting = Waiting for the stream.
# The card's word for pictures this viewer did not paint in time.
share-dropped = pictures not painted
# The same, for one.
one-unpainted = 1 picture not painted
presence-online = Online
presence-speaking = Speaking
presence-muted = Muted
presence-deafened = Deafened
presence-muted-by-admin = Muted by an admin
server-mute = Server mute
undo-server-mute = Undo server mute
server-deafen = Server deafen
undo-server-deafen = Undo server deafen
take-out-of-voice = Take out of voice
volume = Volume
# A sound silenced on this device alone, beside its volume, and its undo.
mute-for-me = Mute for me
unmute-for-me = Unmute for me
# The call header's button and the panel it opens: every sound in the call but one's own.
audio-controls = Audio controls
audio-controls-empty = No one else is in the call.
as-an-admin = As an admin
join-again = Join again
presence-connecting = Connecting
presence-failed = Failed
presence-live = Live
# A seat's mark tooltips: a moderator's mute, no right to speak (one's own, another's), one's own deafen, another's, a moderator's deafen (one's own, another's), and a share.
muted-by-moderators = Muted by moderators
deafened-you = You are deafened
deafened-them = This participant is deafened
deafened-by-moderators-you = You were deafened by moderators
deafened-by-moderators-them = This participant was deafened by moderators
no-speak-you = You can't speak in this channel
no-speak-them = This participant can't speak in this channel
screen-sharing = Screen sharing
# The Live pill's word, written in the case it is shown in: capitals follow each language's own rules.
live-badge = LIVE
presence-reconnecting = Reconnecting
# The side pane's notice of a new version of Chatkord, which About Chatkord says too while it downloads.
update-downloading = Downloading the new version.
update-ready = The new version is ready. Restart to use it.
# The desktop popup that offers the debug report after a run that crashed.
earlier-run-crashed-title = Chatkord did not close properly last time
earlier-run-crashed-body = Click to save a debug report with the log of that run.
update-failed = The update could not be downloaded. It will be tried again later.
update-waits-for-call = The new version is ready. It waits until you leave the call.
# The notice's and About Chatkord's button that starts the new version.
update-restart = Restart
add-title = Add a server
add-body = Paste the invite link you were sent, or type the address of a server you already use.
where-label = Invite link or server address
# The empty field's example: a server address.
where-placeholder = chat.example.invalid
paste = Paste
continue = Continue
preview-title = Is this the right server?
not-this-one = Not this one? Change
invite-works = ✓ Your invite works
owner-invite = Owner invite
sign-in-there = You'll sign in with your account there.
# Text: an invite the server refused, under the address.
invite-refused = This invite doesn't work anymore. It was used up or ran out of time. Ask whoever sent it for a new one.
back = Back
have-account = I have an account there
name-hint = Letters, numbers, dots, dashes and underscores. Capitals are kept.
name-characters = Use letters, numbers, dots, dashes or underscores.
sign-in-instead = Sign in instead
password-again-label = Password again
long-enough = Long enough
matches = Match
differs = Doesn't match
too-common = Too common to be safe
create-action = Create account and join
forgot-password = Forgot password?
ok = OK
new-here = New here?
create-an-account = Create an account
need-invite = New here? You'll need an invite.
paste-one = Paste one
cancel = Cancel
new-password-title = Set a new password
new-password-label = New password
new-password-again-label = New password again
save-and-continue = Save and continue
saving-password = Saving your password…
# The name beside the logo on the welcome window.
wordmark = chatkord
tagline = Voice, screen sharing and chat for your community.
later = Later
quiet-for-now = No one else is here yet. Invite people to get started.
# The same note once others have joined.
invite-more = Invite more people to join you here.
too-many-tries = Too many tries. Wait a few minutes, then try again.
# A certificate expired, revoked or for another name, or a server once vouched for that now signs its own.
untrusted = This server's certificate is not valid, so Chatkord will not connect to it.
# A server that speaks only TLS 1.2 or older.
old-encryption = This server uses an outdated version of TLS, so Chatkord will not connect to it.
# The first-use prompt for a server whose certificate no authority signed: what it is, then what to weigh.
self-signed = This server uses a self-signed certificate.
# Text: what to weigh before trusting it.
self-signed-body = Chatkord cannot verify who operates it. Continue only if you know and trust the server's administrator.
# Over the SHA-256 of a server's key, shown as information.
fingerprint = Fingerprint
trust-server = Trust this server
# A server that presented another key than the one this device trusts for it, and what that may mean.
key-changed = The certificate this server presented does not match the one this device trusts.
key-changed-why = The server's administrator may have replaced it, or the connection may be intercepted.
# Text: what to do about it.
key-changed-body = Nothing was sent to the server. Trust the new certificate only if its administrator confirms the change.
previous-fingerprint = Previous fingerprint
new-fingerprint = New fingerprint
trust-new-certificate = Trust the new certificate
other-version = That server runs another version of Chatkord.
# An ask the server does not know because it runs an older version.
server-too-old = This server is older than this app.
# The server speaks a newer major than this app.
update-to-join = Update Chatkord to join this server.
# Something pasted as an invite link that is not one: cut short, or with more after it.
not-a-link = That isn't a whole invite link. Paste the link you were sent.
# The content area of a server with no text channel, while no call is open.
pick-voice-channel = Pick a voice channel to join.
# The same where the server has a text channel.
pick-channel = Pick a channel to read or join.
# While the pane is folded into a drawer: the content header's button and the empty page's, which open it.
show-channels-button = Channels
show-channels = Show channels
# The grip on the edge of the server pane that resizes it.
pane-width = Resize sidebar
pane-not-answering = Not answering right now.
pane-connecting = Connecting…
pane-signed-out = Not signed in on this device.
# The pane of a server whose key changed: no connection is made to it.
pane-not-connected = Not connected.
# The account strip of a server not signed in.
not-signed-in = Not signed in
# The side pane's heading over the voice channels.
voice-section = Voice
try-now = Try now
pick-another = Pick another server in the list at any time.
dismiss = Dismiss
# Beside the username a signed-out server remembers: sign in as someone else.
not-you = Not you? Use another account
# A sign-in under way on a server's own panel.
signing-in-now = Signing in…
close = Close
copy-address = Copy server address
remove-here = Remove from this device
sign-out-action = Sign out
sign-out-body = You can sign back in at any time.
stay-signed-in = Stay signed in
quit-title = Quit Chatkord?
quit-action = Quit
# Text: the note in the confirmation to remove a server.
remove-body = You'll be signed out here. Your account and the server stay. To come back, you'll need its address or an invite.
owner-leave-body = Give ownership to another member before you leave. Removing it from this device is always possible.
password-doesnt-match = That password doesn't match.
sign-out-instead = Sign out instead
invite-people = Invite people
invite-members = Invite members
server-settings = Server settings
can-be-used-by = Can be used by
works-for = Works for
note-label = Note
recipients-taken-to = Recipients will be taken to
send-invite-link = Send an invite link to a friend:
copied-short = Copied
invite-never-expires = This invite link never expires.
edit-invite-link = Edit invite link
invite-link-settings = Invite link settings
expire-after = Expire after
thirty-minutes = 30 minutes
one-hour = 1 hour
six-hours = 6 hours
twelve-hours = 12 hours
one-day = 1 day
seven-days = 7 days
custom-choice = Custom…
custom-expiration = Custom expiration (seconds)
max-uses = Max number of uses
custom-max-uses = Custom max uses
create-new-link = Create new link
invite-friends-to = Invite friends to { $server }
invite-expires-days = { $days ->
    [one] Your invite link expires in { $days } day.
   *[other] Your invite link expires in { $days } days.
}
invite-expires-hours = { $hours ->
    [one] Your invite link expires in { $hours } hour.
   *[other] Your invite link expires in { $hours } hours.
}
invite-expires-minutes = { $minutes ->
    [one] Your invite link expires in { $minutes } minute.
   *[other] Your invite link expires in { $minutes } minutes.
}
invite-expires-seconds = { $seconds ->
    [one] Your invite link expires in { $seconds } second.
   *[other] Your invite link expires in { $seconds } seconds.
}
custom-expiration-note = Any value from 0 to { $most } seconds. 0 means never expires.
custom-max-uses-note = Any value from 0 to { $most }. 0 means no limit.
uses-option = { $count ->
    [one] 1 use
   *[other] { $count } uses
}
# The invite dialog's Role field, and the invites table's column of it.
role-label = Role
# What an invite with no other role gives, said where the server's roles are not read yet.
member-role = Member
# A segment of a number of one's own: an invite's people, a share's bitrate.
custom = Custom
# What the custom number's slider and field are named for a screen reader.
uses-label = People who can use it
# An invite that gives a role this account may not give.
invite-role-refused = You can't give that role.
optional = Optional
who-is-it-for = Who is it for?
create-invite-link = Create invite link
send-this-link = Send this link to the people you are inviting.
invite-link-label = Invite link
copy = Copy
copied-mark = ✓ Copied
manage-invites = Manage invites
done = Done
invites = Invites
new-invite = New invite
used-head = Used
ends-head = Ends
no-invites = No invites working right now. Make one to invite people.
no-note = No note
# Text: on the server's settings pages.
webhooks-note = View and manage every webhook configured across your server.
webhooks-failed = Failed to load webhooks
# Text: on the server's settings pages.
invites-note = View all invites for this server. To create a new invite, go to a channel and use the invite button.
show-created-date = Show creation date instead of expiration date
inviter = Inviter
uses-column = Uses
expires-column = Expires
created-column = Created
expired = Expired
never = Never
revoke-invite = Revoke invite
# Text: on the server's settings pages.
server-no-invites = This server doesn't have any invite links yet. Go to a channel and create an invite to invite people.
invites-failed = Failed to load invites
banned-users = Banned users
bans-note = View and manage banned users.
search-bans = Search bans
no-banned-users = No banned users
no-bans-note = No users are currently banned from this server.
bans-failed = Failed to load bans
no-bans-found = No bans found matching your search.
revoke-ban = Revoke ban
revoke-ban-body = Are you sure you want to revoke the ban for { $name }? They will be able to rejoin the server.
revoked-ban = Revoked ban for { $name }
uses-of = { $uses } / { $most }
delete-invite-title = Delete this invite?
delete-invite-body = Anyone who hasn't used it yet won't be able to join with it.
delete-invite = Delete invite
cant-delete-invite = You can't delete this invite.
plain-text-only = Use plain text only.
members = Members
reset-password-action = Reset password
make-owner = Make owner
choose-new-owner = Choose a new owner
also-delete-my-messages = Also delete my messages
shown-as-deleted-for-everyone = They'll show as deleted for everyone.
# Server settings › Members: its two lists, the search over them, and a banned member's row.
who-to-list = Who to list
banned = Banned
search-members = Search members
search-by-name = Search by name or username
clear-search = Clear search
no-one-banned = No one is banned.
unban = Unban
# Server settings › Roles: its heading, main action and what it says of the order.
roles = Roles
create-role = Create role
roles-hint = Members act only on the members and roles below their highest role.
# Its second sentence, said after it in the same paragraph.
roles-hint-move = Drag a role, or press Alt and an arrow key, to change its place.
# The list of roles, as a screen reader names it.
roles-highest-first = Roles, highest first
# Beside the owner role in the list, and beside the default role.
server-owner = Server owner
everyone = Everyone
role-name = Role name
role-colour-help = Shown beside the members who hold it.
# Text: in place of the owner role's settings.
owner-role-body = The owner holds every word and acts on everyone. This role moves only when the server's ownership does, from Members.
default-role-body = Everyone holds it, and it stays last.
give-only-held = You can give only the words you hold.
delete-role = Delete role
create-role-title = Create a role
# The new role's name field, while empty.
new-role = New role
# The confirmation to delete a role: its name.
delete-role-body = Are you sure you want to delete the { $name } role? Any members with this role will no longer have it.
role-editor-note = Configure role settings and permissions
role-color = Role color
# Text: on a role's page.
role-color-note = Type a color (hex, rgb(), hsl(), or name) or use the picker.
# Text: on a role's page.
color-invalid = That doesn't look like a valid color. Try hex, rgb(), hsl(), or a CSS color name.
role-name-required = Role name is required
role-name-required-note = Give the role a name before saving.
# Text: on a role's page.
clear-permissions-note = Use this button to quickly clear all permissions.
clear-permissions = Clear permissions
search-permissions = Search permissions
no-permissions-found = No permissions found
server-wide = Server-wide
channel-access = Channel access
messages-and-media = Messages & media
audio-and-video = Audio & video
# Text: on a role's page.
role-above-yours = You cannot edit a role at or above your highest role
# Text: on a role's page.
grant-not-held = You cannot grant a permission you don't have
# Text: on a role's page.
grant-would-remove = You cannot remove this permission because it would remove it from you
roles-updated = Roles updated successfully
role-created = Role created successfully
role-deleted = Role deleted successfully
edit-role-title = Edit "{ $name }"
# Each grant word: its name, and the line under it.
grant-channel-read = View channel
# Text: the line under the permission.
grant-channel-read-line = See channels by default. Channels that deny it stay hidden.
grant-send-message = Send messages
# Text: the line under the permission.
grant-send-message-line = Send messages in channels.
grant-add-reactions = Add reactions
# Text: the line under the permission.
grant-add-reactions-line = Add new reactions to messages.
grant-attach-files = Attach files
# Text: the line under the permission.
grant-attach-files-line = Upload files and media in messages.
grant-manage-messages = Manage messages
# Text: the line under the permission.
grant-manage-messages-line = Delete other members' messages. Pinning is controlled separately.
grant-pin-messages = Pin messages
# Text: the line under the permission.
grant-pin-messages-line = Pin or unpin any message.
grant-mention-everyone = Use @everyone/@here and @roles
# Text: the line under the permission.
grant-mention-everyone-line = Mention everyone or any role (even if the role isn't set to be mentionable).
grant-start-voice = Connect to voice
# Text: the line under the permission.
grant-start-voice-line = Join voice channels and hear others.
grant-speak = Speak
# Text: the line under the permission.
grant-speak-line = Talk in voice channels. Without this permission, members stay muted until someone with the “Mute members” permission unmutes them.
grant-share-screen = Share screen
# Text: the line under the permission.
grant-share-screen-line = Share a screen and its sound in a call.
grant-share-camera = Turn on camera
# Text: the line under the permission.
grant-share-camera-line = Send their camera in a call.
grant-moderate-voice = Mute members
# Text: the line under the permission.
grant-moderate-voice-line = Mute someone for everyone, or take them out of a call.
grant-invite-member = Create invite links
# Text: the line under the permission.
grant-invite-member-line = Invite new people to the server with an invite link.
grant-manage-channel = Manage channels
# Text: the line under the permission.
grant-manage-channel-line = Create, edit, or delete channels and categories.
grant-manage-members = Manage members
# Text: the line under the permission.
grant-manage-members-line = See usernames; kick, ban and unban; reset a password.
grant-manage-roles = Manage roles
# Text: the line under the permission.
grant-manage-roles-line = Create, edit, or delete roles below your highest role. Also allows editing channel permission overwrites.
grant-manage-emoji = Manage emoji
# Text: the line under the permission.
grant-manage-emoji-line = Upload, rename and delete the server's own emoji.
grant-manage-webhooks = Manage webhooks
# Text: the line under the permission.
grant-manage-webhooks-line = Create, edit, or delete webhooks.
grant-manage-server = Manage server
# Text: the line under the permission.
grant-manage-server-line = Edit global settings like name, description, and icon.
# Text: under a permission, in a channel's settings.
grant-channel-read-channel-line = See this channel. Denying it for @everyone makes the channel private.
# Text: under a permission, in a channel's settings.
grant-send-message-channel-line = Send messages in this channel.
# Text: under a permission, in a channel's settings.
grant-manage-messages-channel-line = Delete other members' messages in this channel. Pinning is controlled separately.
# Text: under a permission, in a channel's settings.
grant-pin-messages-channel-line = Pin or unpin any message in this channel.
# Text: under a permission, in a channel's settings.
grant-attach-files-channel-line = Upload files and media in this channel.
# Text: under a permission, in a channel's settings.
grant-mention-everyone-channel-line = Mention everyone or any role in this channel (even if the role isn't set to be mentionable).
# Text: under a permission, in a channel's settings.
grant-add-reactions-channel-line = Add new reactions to messages in this channel.
# Text: under a permission, in a channel's settings.
grant-start-voice-channel-line = Join this voice channel and hear others. Denying it along with View channel for @everyone makes the channel private.
# Text: under a permission, in a channel's settings.
grant-speak-channel-line = Talk in this voice channel. Without this permission, members stay muted until someone with the “Mute members” permission unmutes them.
# Text: under a permission, in a channel's settings.
grant-share-screen-channel-line = Share a screen and its sound in this voice channel.
# Text: under a permission, in a channel's settings.
grant-share-camera-channel-line = Turn on a camera in this voice channel.
channels = Channels
create-channel = Create channel
create-channel-title = Create a channel
create-voice-channel = Create a voice channel
channel-name-label = Name
channel-example = Movie night
rename = Rename
delete = Delete
save = Save
delete-voice-body = Everyone in it leaves the call. This can't be undone.
cant-manage-channels = You can't manage channels.
channel-gone = This channel was deleted.
# The person's profile page, in its nav and over it.
# Beside the username on the profile page.
# Beside the name others see: a change not saved yet.
press-enter-to-save = Press Enter to save
saving = Saving…
saved = ✓ Saved
name-not-accepted = That name can't be used. Choose another.
# The name of the person's own page of settings, in its nav and over it.
account = Account
change-password-action = Change password
change-password-title = Change password
change-password-line = Changing it signs you out on your other devices.
current-password-label = Current password
save-password-action = Save password
same-as-now = That's the password you have now.
password-not-accepted = That password can't be used. Choose another.
on-this-device = On this device.
leave-action = Leave
# A toast.
password-changed = Password changed. Your other devices are signed out.
# The title over the settings pages.
settings-label = Settings
# The connection popover: its title (also the bars' name), the three grades, its two columns and their rows.
stats-title = Connection
quality-good = Good
quality-fair = Fair
quality-poor = Poor
stats-sending = Sending
stats-receiving = Receiving
stats-rate = Rate
stats-packets = Packets
stats-round-trip = Round trip
# Under the connection popover's graph, at its latest look.
stats-now = now
stats-lost = Lost
stats-this-call = This call
stats-alone = No one else is sending.
# The stats popover's section about this account's own share.
stats-your-share = Your stream
# The stats popover's section about this account's own camera, its rows the share's.
stats-your-camera = Your camera
# The name a screen reader says of that popover's tabs for one's own stream and camera, while both are sent.
stats-your-video = Your video
# A row of that section.
stats-codec = Codec
# A row of that section.
stats-encoder = Encoder
# A row of that section.
stats-size = Size
# A row of that section.
stats-frame-rate = Frame rate
# That row's figure while nobody watches the stream, so it sends none.
stats-not-sending = Not sending
# The rate row's figure while nobody watches the stream.
stats-rate-none = —
# A row of that section.
stats-frames-sent = Frames sent
stats-key-frames = Key frames
stats-resent = Resent
stats-restarts = Encoder restarts
# A row of that section, shown only while the link holds the picture back.
stats-limited-by = Limited by
# What limits it.
stats-bandwidth = bandwidth
# The encoder's path, with the interface after it.
hardware = Hardware
software = Software
# Settings › Voice and video: the page's name, the nav group it is in, what the microphone's bar says, the test
# sound's button and its toast, and a saved device that is not plugged in.
voice-and-video = Voice & video
notifications = Notifications
# A call's Voice options, beside Audio controls: how the call is drawn.
voice-options = Voice options
hide-people = Hide people with no picture
always-show-controls = Always show voice controls
hide-own-share = Hide my own share
# Settings › Appearance and what it holds.
appearance = Appearance
theme-label = Theme
theme-system = Match system
theme-light = Light
theme-dark = Dark
colour-label = Color
colour-area = Color and brightness
colour-hue = Hue
colour-hex = Hex
colour-hex-hint = Use six hex digits, like #FF8A5B.
colour-open = Open color picker
overview = Overview
# The server's picture row: its buttons, and the word while one goes up.
choose-picture = Choose a picture
change-picture = Change picture
remove-picture = Remove
uploading = Uploading…
# The one row of a settings table while its list is on its way.
loading-list = Loading…
server-name = Server name
# Account page: the section of the username, name, picture and color.
# Server settings › Overview: the section of the server's picture, name and color, and the picture's name.
server-heading = Server
picture-label = Picture
# Settings › Appearance: the section of theme, zoom, contrast and language.
display-heading = Display
# The profile's color: its name, and under it who sees it, or that none is picked yet.
name-not-allowed = Only an admin can change this.
set-up-body = You own this server. Give it a name, a picture and a color people will recognize.
skip-for-now = Skip for now
# Settings › Appearance: the language the window is said in, and its first choice, the system's.
language-label = Language
language-system = Match system
# The Language field while it matches the system: the language the system asks for, in its own name.
language-system-named = Match system ({ $system })
# Settings › Appearance: how a text channel's messages are drawn, each choice in pixels with its default, and a
# preview of two runs drawn as chosen.
messages-heading = Messages
run-gap-label = Space between message groups
# A size or a space in pixels, as a screen reader names a choice of it.
pixels = { $count ->
    [one] { $count } pixel
   *[other] { $count } pixels
}
preview-label = Preview
# The preview's five messages, each by the person.
preview-how-messages-appear = This is how messages appear
preview-display-modes = With different display modes available
preview-spacing-and-size = Customize the spacing and size
preview-waiting-for-you = Waiting for you to...
preview-dense-mode = ... turn dense mode on. Nice!
test-microphone = Speak to test your microphone
play-test-sound = Play a test sound
stop-test = Stop test
testing-voice = You hear yourself a moment late. Use headphones.
# The voice settings' camera card: each camera, the picture asked of it, a preview and the mirror.
camera = Camera
camera-resolution = Resolution
camera-frame-rate = Frame rate
test-camera = Test camera
starting-camera = Starting camera…
# The camera's frame in the voice settings, while no picture is coming.
camera-off-hint = Your camera is off. Test it to see yourself here.
mirror-camera = Mirror camera
# What a screen reader says of a person in the side pane's list whose camera is on.
camera-on = Camera on
# A loudness or a gain, in whole decibels: "-48 dB".
decibels = { $db } dB
# The voice settings' card of what the microphone goes through before it is sent.
voice-processing = Voice processing
echo-cancellation = Echo cancellation
echo-cancellation-hint = Keeps what your speakers play out of your microphone.
noise-suppression = Noise suppression
suppression-rnnoise = RNNoise
suppression-rnnoise-hint = Removes more background noise, like typing and fans.
microphone-volume-hint = Turn off automatic gain to set it yourself.
noise-gate = Noise gate
noise-gate-hint = Sends nothing while you are quiet.
gate-threshold = Threshold
set-from-room = Set from my room
# The voice settings' switch of the window's own sounds, and what it covers.
event-sounds = Event sounds
# Settings › Notifications: the sound of a message that would alert, kept apart from the window's own sounds.
message-sounds = Message sounds
message-sounds-note = A sound when a message would alert you, unless you're reading its conversation.
start-minimized = Start minimized
close-to-tray = Close to tray
remember-window = Remember window size and position
show-tray-icon = Show system tray icon
minimize-to-tray = Minimize to tray
no-tray = Some Linux desktops show no tray. There, closing the window quits Chatkord.
# The About page of this device's settings and of a server's: what the build is, its license and where its source is,
# and the projects it is built with.
about = About
about-version = Version
about-protocol = Protocol
about-licence = License
about-source = Source
about-client = Client
about-server = Server
# Where this build's source is: a release's tag ("tag v0.9.0"), the commit a pre-release was built from, or neither
# for a build run from its own tree.
source-tag = tag { $tag }
source-commit = commit { $commit }
source-local = a local build
# Text: the license, under the client's facts.
free-software = Chatkord is free software: you may share and change it under the GNU General Public License, version 3 or later.
built-with = Built with
built-with-body = These projects are part of Chatkord, each under its own license.
notices-in-package = The notices come with the installed package.
# About Chatkord's debug report: the row, its dialog and the file it saves. The report holds only counts, words and
# product names, never a name, an address or a message.
debug-report = Debug report
client-debug-report = Client debug report
client-debug-report-line = Contains no names, addresses or messages.
download-report = Download
# At the foot of the first-run window, where a person who cannot get further can still make the client's report.
report-ask = Something not working?
report-ask-link = Download a debug report
server-debug-report = Server debug report
server-debug-report-line = Contains no member data, messages, addresses or keys.
# Text: the note in the debug report's dialog.
report-body = The file contains only what is listed below; a long log is listed by its newest lines. It is not sent anywhere.
report-downloaded = Downloaded as { $file }.
report-not-saved = Couldn't save the file.
report-not-made = Couldn't make the report.
report-preparing = Preparing…
report-too-many = Too many requests. Try again shortly.
report-gone = The report is no longer there. Ask for it again.
# The report's dialog lists a log's newest lines: how many are shown, of how many the log holds.
report-log-cut = Showing the last { $shown } of { $total } lines; the file holds them all.
update-unchecked = Chatkord has not checked for updates yet.
update-checking = Checking for updates…
update-up-to-date = Chatkord is up to date.
update-version-ready = Version { $version } is ready. Restart to use it.
update-version-waits = Version { $version } is ready. It waits until you leave the call.
update-not-checked = Couldn't check for updates. Try again later.
updates-in-package = Updates come with the installed package.
check-for-updates = Check for updates
# The tray icon's menu; its Mute and Deafen are the call bar's words.
tray-open = Open Chatkord
tray-quit = Quit Chatkord
tray-restart = Restart to update
not-connected = Not connected
nothing-answers = Nothing answers at that address.
no-such-host = No server could be found by that name.
no-network = This device isn't connected to the internet. Check your connection, then try again.
not-a-chatkord-server = That address is not a Chatkord server.
no-answer-in-time = The server did not answer in time.
server-stopped-answering = The server stopped answering.
connection-ended = The connection to the server ended.
not-connected-there = This device is not connected to that server now.
no-greeting = That server took the connection but did not answer in time.
start-no-graphics = Chatkord cannot start: no graphics card here can show its window.
start-no-window = Chatkord cannot start: its window could not be opened.
start-failed = Chatkord cannot start. Something went wrong that it could not get past.
start-too-slow = Chatkord took too long to start, so it stopped. Its log says where it waited.
server-unreadable = That server answered something Chatkord can't read.
# A refusal, by the code the server answered with.
refused-unsaid = The server refused without saying why.
refused-unknown-op = That server doesn't know this request.
refused-unreadable = The server couldn't read what this device sent.
refused-signed-out = This session is not signed in; sign in again.
refused-not-allowed = Your account may not do that.
refused-too-soon = That was too soon; try again in a moment.
refused-unavailable = That server isn't available now; try again later.
refused-not-found = That isn't there, or your account can't see it.
refused-invalid = The server couldn't take that request.
refused-already-in-voice = This account is already in voice.
refused-name-taken = That name is taken.
refused-store-full = The server's disk is full.
refused-list-changed = The list changed meanwhile; try again.
refused-no-voice-address = This server can't take calls until its public address is set.
refused-no-voice-address-manage = Set this server's public address in Server settings › Hosting so calls can connect.
# A join to a voice channel at its user limit, and a camera asked for past the room's camera limit.
refused-room-full = This voice channel is at its user limit. Try again later or join a different channel.
refused-cameras-full = This channel is at its camera limit.
voice-channel-closed = The voice channel was closed.
closed-signed-out = This session was ended elsewhere; sign in again.
closed-session-expired = This session expired; sign in again.
closed-kicked = An admin signed you out everywhere. Sign in again to continue.
closed-unreachable = The server stopped hearing from this client.
closed-client-shutdown = This session is over, as asked.
closed-server-stopping = The server is restarting; connect again in a moment.
closed-moved = This account joined voice from another device.
closed-not-allowed = Your roles on this server changed, so you left voice.
closed-channel-deleted = The voice channel was deleted, so you left it.
closed-taken-out = An admin took you out of the voice channel.
closed-over-rate = This device sent more than the server allows, so it left the voice channel.
closed-password-changed = Your password was changed on another device. Sign in with the new one.
closed-password-reset = An admin reset your password. Sign in with the temporary password they gave you.
closed-account-deleted = This account was deleted from this server.
closed-banned = An admin banned this account from this server.
picture-unreadable = That picture can't be read. Choose another one.
file-signed-out = This session is not signed in; sign in again.
cant-change-picture = You can't change this server's picture.
picture-gone = That picture is no longer on the server.
not-a-picture = That isn't a PNG, JPEG or WebP picture.
server-full = The server has no room for more files. Ask whoever runs it.
too-many-requests = Too many requests; try again in a moment.
# The server holds as many connections as it may.
server-busy = The server is busy; try again in a moment.
server-couldnt-do-it = The server couldn't do that. Try again later.
file-not-taken = The server didn't take that file.
# The composer's strip: more files picked than a message carries, or one whose name a server cannot take.
too-many-files = A message carries at most 10 files.
file-name-refused = That file's name can't be sent. Rename it and try again.
no-file-picker = This system has no file picker.
no-save-dialog = This system has no way to ask where to save a file.
link-not-opened = That link couldn't be opened.
file-unreadable = That file can't be read.
# A file sent from this device, or saved to it, that could not be read or written there.
file-on-device = That file couldn't be read or written on this device.
cant-attach-files = You can't attach files in this channel.
cant-add-emoji = You can't add emoji to this server.
file-gone = That file is no longer on the server.
emoji-too-large = That picture is over { $size }. Choose a smaller one.
# An attachment over the most the server takes for one file, as its host set it: "50 MB".
file-too-large = This file is over { $size }.
file-too-large-unsaid = This file is larger than this server takes.
# The account's files at the most this server keeps for one account, as its host set it: "1 GB".
files-used = You've used your { $size } for files on this server.
files-used-unsaid = You've used all the room this server keeps for your files.
screen-unreachable = The screen could not be reached.
screen-needs-copy = This screen cannot be shared without copying it, which is not done.
screen-size-unshareable = This screen has a size that cannot be shared.
capture-stopped = Sharing the screen stopped working.
capture-needs-pipe-wire = Sharing the screen needs PipeWire, which this device does not have.
share-ended = The screen is no longer being shared.
screen-silent = The screen sent no picture in that time.
encoder-refused-size = This device's video encoder would not take the screen at this size.
video-hardware-closed = This device's video hardware did not open.
screen-resized = The screen changed size while it was being shared.
# Text: a share that could not begin.
video-hardware-needs-copy = This device's video hardware cannot take the screen's pictures without copying them, which is not done.
encode-stopped = Encoding the screen stopped working.
share-sound-needs-pipe-wire = The share's sound needs PipeWire, which this device does not have.
share-sound-needs-newer-windows = This version of Windows cannot share sound.
share-sound-stream = The share's sound could not start.
share-sound-stopped = The share's sound stopped; Chatkord is trying to bring it back.
camera-denied = Your system's privacy settings don't let Chatkord use the camera.
camera-busy = Couldn't turn on the camera. Another app may be using it.
camera-gone = The camera was disconnected.
camera-format = This camera offers no picture Chatkord can send.
camera-unavailable = Cameras aren't available on this system yet.
voice-offer = The server's voice details could not be read.
voice-engine = Your voice could not be set up on this device.
call-faulted = This call stopped after a fault in Chatkord; reconnecting to the server.
engine-stalled = Your device did not answer in time.
sound-stopped = Sound stopped working. Restart Chatkord.
already-sending = That is already being sent.
sound-unavailable = Sound could not be started on this device.
device-missing = That sound device is not here.
device-refused = That sound device could not be used.
picker-no-portal = Screen sharing is not available: no screen-share portal is installed.
picker-needs-newer-windows = Sharing the screen needs a newer version of Windows.
picker-unavailable = Screen sharing is not available on this system yet.
nothing-chosen = Nothing was chosen to share.
picker-failed = The desktop could not start the share.
cannot-decode = This device cannot decode the stream.
screen-not-carried = The server can't send you this stream now.
share-sound-not-carried = The server can't send you this stream's sound now.
# Over a watched stream's card, above its name, while this computer cannot decode it as fast as it comes.
cant-keep-up = This computer can't keep up with this stream.
# In a watched stream's popover, a warning, while the same holds.
cant-keep-up-note = This computer can't keep up with this stream

## Sentences that name something: a server, a person, a number.

# Under the server's picture row: what it takes, from the bounds the server keeps.
not-found = No server answers at “{ $host }”. Check the spelling.
not-chatkord = “{ $host }” isn't a Chatkord server.
# A call whose media never connected, or whose voice address named nothing this device may reach.
voice-unreached = Voice couldn't reach { $host } on port { $port }; a firewall may block it.
# What this call has sent, and has received, as a size.
sent-size = ↑ { $size }
received-size = ↓ { $size }
# A monitor in our picker, by its place in the list (from 1).
screen-numbered = Screen { $number }
# The heading of the connection popover's graph: how far back it reaches.
round-trip-over = Round trip in ms, last { $minutes } minutes
# A mark under the connection popover's graph: how many minutes back.
minutes-ago = { $minutes } min
# The connection popover's key frames of this account's share: made by its encoder, asked for by its viewers.
key-frames-count = { $made } made · { $asked } asked
# A watched screen's popover: how often its picture froze, and the longest, in seconds with one decimal, the catalog's own separator.
froze = { $times ->
    [one] Froze once
   *[other] Froze { $times } times
}, the longest { $seconds } s
# A watched screen's popover: frames its decoder refused.
not-decoded = { $frames ->
    [one] 1 frame not decoded
   *[other] { $frames } frames not decoded
}
# A day in UTC, as an invite stops working: the day of the month, and the month from 1.
day-month = { $day } { $month ->
    [1] January
    [2] February
    [3] March
    [4] April
    [5] May
    [6] June
    [7] July
    [8] August
    [9] September
    [10] October
    [11] November
   *[12] December
}
# When an invite stops working.
until = · until { day-month }
youll-own = You'll own { $server }.
create-title = Create your account on { $server }
sign-in-title = Sign in to { $server }
# Spaces in a username, and the name with dots instead.
spaces = No spaces. Try { $name }
# A username, an invite's note or a channel's name longer than any may be.
no-more-than = No more than { $most } characters.
taken = The name “{ $name }” is taken on { $server }. Is it yours?
# A new password's placeholder: the fewest characters it may have.
at-least = At least { $fewest } characters
to-go = { $left } more to go
no-answer = { $server } didn't answer. Check your connection and try again.
already-have = Already have an account on { $server }?
wrong = That username or password doesn't match on { $server }.
forgot = Only the owner or an admin of { $server } can reset it. Ask one of them for a temporary password, then sign in with it.
creating = Creating your account on { $server }…
signing-in = Signing in to { $server }…
connecting = Connecting to { $server }…
new-password-body = You signed in with a temporary password for { $server }. Choose your own to continue.
welcome = Welcome to { $server }.
seen-as = Others see you as “{ $name }”. You can change your name in Profile.
you-own = You own { $server }
# The title of the set-up dialog a server's owner sees first.
set-up = Set up { $server }
# Why a remembered account must sign in again: its session ran out.
sign-in-expired = Your sign-in has expired. Sign in again to continue.
# The same: it signed out on another device.
signed-out-elsewhere = You were signed out of { $server } on another device. Sign in again to continue.
# The same: its account was deleted.
account-deleted-on = Your account on { $server } was deleted. To come back, you'll need a new invite.
# A server that does not answer, as its panel's title.
not-answering = { $server } isn't answering
# When the next try is, in whole seconds.
trying-in = You're still signed in. { $seconds ->
    [0] Trying again now.
    [one] Trying again in 1 second.
   *[other] Trying again in { $seconds } seconds.
} Your other servers keep working.
lost = Connection to { $server } lost. Reconnecting…
# Back after a drop that left this call.
back-after-drop = You're back. You left { $channel } when the connection dropped.
rejoin = Rejoin { $channel }
# Where the account is: in this voice channel.
in-channel = In { $channel }
# A voice channel's row: a click joins it, or moves the call to it.
join-channel = Join { $channel }
# The row of the channel this account's call is in: a click opens the call.
open-channel = Open { $channel }
# A microphone or speaker that is not connected, and the device used instead.
sound-gone = “{ $was }” isn't connected, so Chatkord uses “{ $now }”.
# The same, and the system's default is used instead.
sound-gone-to-default = “{ $was }” isn't connected, so Chatkord uses the default.
# A microphone or speaker that was not connected and is again.
sound-back = “{ $name }” is connected again.
# The title of a call whose channel was deleted.
channel-was-deleted = { $channel } was deleted
# The title of a call that could not be made.
could-not-join = Couldn't join { $channel }
raised-on = You have a higher role on { $server } now
no-longer-on = You're no longer on { $server }
# The heading of the panel of a server that presented another key than the one this device trusts.
identity-changed = The identity of { $server } has changed
# Why a server's panel asks for the password: this device signed out of it.
signed-out-here = You signed out of { $server } on this device.
sign-out-of = Sign out of { $server }
sign-out-title = Sign out?
remove-title = Remove { $server } from this device?
remove-action = Remove { $server }
# The deleted account's panel's one way on.
remove-from-here = Remove { $server } from this device
leave-server = Leave { $server }
leave-title = Leave { $server }?
leave-body = This deletes your account on { $server }. To come back, you'll need a new invite.
# A confirmation's note when the server holds this window's call: the channel.
also-leaves-call = You'll also leave the call in { $channel }.
# Closing the window during a call asks first: the call's channel.
quit-leaves-call = Closing Chatkord leaves the call in { $channel }.
copied = Address of { $server } copied
you-left = You left { $channel }
# An administrator took the account out of a channel.
out-of = You're out of { $channel }
# What an administrator did.
taken-out-of = An admin took you out of { $channel }.
# The same, said while another server is open: the channel and the server it is on.
taken-out-on = An admin took you out of { $channel } on { $server }.
# Text: an administrator muted this account for everyone: what its own microphone is once they undo it.
held-own-muted = An admin muted you for everyone. When they undo it, your microphone is muted, as you set it.
# Text: the same, its microphone on.
held-own-on = An admin muted you for everyone. When they undo it, your microphone is on.
# The microphone button's tip while an administrator holds this account muted.
held-tip = An admin muted you for everyone
already-listed = { $server } is already in your list.
open-server = Open { $server }
# The invite dialog's title: the server.
invite-to = Invite people to { $server }
# How many an invite admits.
people = { $count ->
    [one] 1 person
   *[other] { $count } people
}
# A watched screen's heading: whose it is.
screen-of = { $name }'s stream
# The card of a watched screen playing in a window of its own.
screen-out = { $name }'s stream is in its own window
# A watched screen over the whole display, as a screen reader names it: whose it is.
full-screen-of = { $name }'s stream, full screen
# The popover of how loud a shared screen's sound plays here, and its row in Audio controls: whose screen it is.
sound-from-screen = Sound from { $name }'s stream
# A watched screen's picture while its connection comes back.
reconnecting-to = Reconnecting to { $name }'s stream…
# One's own share's sound, from a window's app.
sound-of = Sound: { $name }
# One's own screen sent smaller than it is: the screen's size.
scaled-from = Scaled from { $size }
# One's own screen sent below what was chosen because the rate chosen is too low for it: what it was, and the limit.
reduced-ceiling = Reduced from { $from }: { $rate } limit
# The same, because the screen's content needs more than the rate: what it was, and the rate.
reduced-busy = Reduced from { $from }: content exceeds { $rate }
# The same, under an automatic rate: what it was.
reduced-busy-connection = Reduced from { $from }: content exceeds the connection
# The same, because the encoder could not keep up: what it was.
reduced-encoder = Reduced from { $from }: encoder overloaded
# The reason the system is given for keeping the device awake during a call, where it lists what does.
keeping-awake = In a call
# How many days an invite works.
for-days = { $count ->
    [one] 1 day
   *[other] { $count } days
}
# What a link just made admits: how many, and until when.
invite-terms = { $people } · { $role } · until { day-month }
# The same, and its note.
invite-terms-noted = { $people } · { $role } · until { day-month } · { $note }
# How many times an invite was used, of how many it admits.
used = { $used } of { $of }
# The server keeps as many working invites as it may.
too-many-invites = There are already { $most } working invites. Delete one first.
# The custom number of people is not one an invite admits: the most it may.
uses-out-of-range = Pick a number from 1 to { $most }.
# The server holds as many channels as it may.
too-many-channels = There are already { $most } channels. Delete one first.
rename-title = Rename { $name }
delete-channel-title = Delete { $name }?
delete-channel-action = Delete { $name }
# How many are in a voice channel's call.
in-the-call = { $count } in the call
# A member's row under their name: their username and highest role, on this account's own row too, and banned.
placed = @{ $handle } · { $place }
placed-you = @{ $handle } · { $place } · you
handle-only = @{ $handle }
handle-you = @{ $handle } · you
handle-banned = @{ $handle } · Banned
# The members page's two lists, by how many each holds.
members-count = Members ({ $count })
banned-count = Banned ({ $count })
# A search of the members that finds no one: what is typed.
no-one-matches = No one matches “{ $query }”.
# The menus on a member's row: their display name.
roles-for = Roles for { $name }
more-for = More for { $name }
kick-member = Kick { $name }
kick-title = Kick { $name }?
kick-body = { $name } is signed out on every device. Their account stays, so they can sign in again; to keep them out, ban them.
kicked = { $name } was signed out everywhere.
cant-kick = You can't kick { $name }.
ban-member = Ban { $name }
ban-title = Ban { $name }?
ban-body = { $name } is signed out everywhere and can't sign in to { $server } until they're unbanned. Their messages stay.
unban-member = Unban { $name }
unban-title = Unban { $name }?
unban-body = { $name } can sign in to { $server } again with their own password.
cant-ban = You can't ban { $name }.
cant-unban = You can't unban { $name }.
# A change to a role the server refused as not allowed: the role's name.
cant-change-role = You can't change { $role }.
# Text: why a role cannot be edited.
role-locked = You cannot edit this role because it is at or above your highest role
# Where a new role starts: the default role's name.
create-role-body = It starts just above { $role } and adds nothing until you give it words.
# The server holds as many roles as it may.
too-many-roles = A server holds at most { $most } roles.
cant-change-roles = You can't change { $name }'s roles.
cant-reset = You can't reset { $name }'s password.
reset-title = Reset { $name }'s password?
reset-body = { $name } will be signed out everywhere. You'll get a temporary password to give them.
temporary-for = Temporary password for { $name }
hand-over = Share it with { $name } privately, in person or in a message. They choose their own password when they sign in.
transfer-title = Make { $name } the owner of { $server }?
transfer-body = You'll keep the role just below theirs, if there is one. Only { $name } can give ownership back.
transfer-action = Make { $name } the owner
# A share that ended without being stopped, or could not begin, and why.
share-stopped = Your share stopped. { $why }
# A picture over the most a server takes, in megabytes.
picture-too-large = That picture is over { $size }. Choose a smaller one.
# A picture over the most pixels on a side a server takes.
picture-too-wide = That picture is over { $pixels } pixels on a side. Choose a smaller one.

# A text channel: the side pane's heading over the text channels.
text-section = Text
# The composer's name, and what it shows while empty.
message-channel = Message #{ $channel }
send = Send
# Send's tooltip while the composer holds more than a message may.
too-long-to-send = Too long to send
# In place of the composer where this account's roles do not let it send.
cannot-send = You can't send messages in #{ $channel }.
# A deleted message's place in its run.
message-deleted = Message deleted
# After an edited message's words.
edited = (edited)
# An alert's title in a message, `> [!NOTE]`, by its kind.
alert-note = Note
alert-tip = Tip
alert-important = Important
alert-warning = Warning
alert-caution = Caution
# The author of a message whose account is gone.
former-member = Former member
# A day said against today, as a pin's time, a found file's day and a thread's last reply say it.
today = Today
yesterday = Yesterday
day-line = { $weekday ->
    [1] Monday
    [2] Tuesday
    [3] Wednesday
    [4] Thursday
    [5] Friday
    [6] Saturday
   *[7] Sunday
} { day-month }
# A day in full, as a day line and the edited tooltip say it: "Wednesday, 9 December 2026".
day-full = { $weekday ->
    [1] Monday
    [2] Tuesday
    [3] Wednesday
    [4] Thursday
    [5] Friday
    [6] Saturday
   *[7] Sunday
}, { day-month } { $year }
# The tooltip over "(edited)", and a time token's: the day in full, then the time (to the minute, to the second).
edited-at = { day-full } { $time }
# A time token in a message, `d`: the date in digits.
time-date = { $day }/{ $month }/{ $year }
# A time token, `D`: the date with its month named.
time-long-date = { day-month } { $year }
# A time token, `f`: the date with its month named, and the clock.
time-date-time = { day-month } { $year } { $time }
# A time token, `s` and `S`: the date in digits, and the clock.
time-short-date-time = { $day }/{ $month }/{ $year } { $time }
# A time token, `R`, for a moment before now: how long ago, in whole seconds, minutes, hours, days, weeks, months or years.
time-ago = { $unit ->
    [second] { $count ->
        [one] { $count } second ago
       *[other] { $count } seconds ago
    }
    [minute] { $count ->
        [one] { $count } minute ago
       *[other] { $count } minutes ago
    }
    [hour] { $count ->
        [one] { $count } hour ago
       *[other] { $count } hours ago
    }
    [day] { $count ->
        [one] { $count } day ago
       *[other] { $count } days ago
    }
    [week] { $count ->
        [one] { $count } week ago
       *[other] { $count } weeks ago
    }
    [month] { $count ->
        [one] { $count } month ago
       *[other] { $count } months ago
    }
   *[year] { $count ->
        [one] { $count } year ago
       *[other] { $count } years ago
    }
}
# A time token, `R`, for a moment after now: how long from now.
time-from-now = { $unit ->
    [second] { $count ->
        [one] in { $count } second
       *[other] in { $count } seconds
    }
    [minute] { $count ->
        [one] in { $count } minute
       *[other] in { $count } minutes
    }
    [hour] { $count ->
        [one] in { $count } hour
       *[other] in { $count } hours
    }
    [day] { $count ->
        [one] in { $count } day
       *[other] in { $count } days
    }
    [week] { $count ->
        [one] in { $count } week
       *[other] in { $count } weeks
    }
    [month] { $count ->
        [one] in { $count } month
       *[other] in { $count } months
    }
   *[year] { $count ->
        [one] in { $count } year
       *[other] in { $count } years
    }
}
# The time over a message: its day, or the date where it is older than yesterday.
message-moment = { $day } at { $time }
message-dated = { $month }/{ $day }/{ $year } { $time }
# At the top of the list while older messages are read.
loading-older = Loading older messages…
# Over the composer while the newest messages are not shown.
viewing-older = You're viewing older messages
jump-to-present = Jump to present
# A channel's beginning, at the top of its list: its welcome, and under it what this is. A voice channel's chat
# says the same of itself, by its name alone.
channel-welcome = Welcome to #{ $channel }!
channel-start = This is the start of the #{ $channel } channel.
voice-chat-welcome = Welcome to { $channel }!
voice-chat-start = This is the start of the { $channel } channel.
# A message's menu.
copy-text = Copy text
# A code block's copy button, which says copied-short once it copied.
copy-code = Copy code
edit = Edit
# The field a message is edited in, and the line under it: the two words are links.
edit-message = Edit message
edit-escape = Esc to
edit-enter = · Enter to
edit-cancel = cancel
edit-save = save
# A hidden spoiler in a message, for a screen reader, and one shown with its words.
spoiler-hidden = Spoiler, hidden. Press to show it.
spoiler-shown = Spoiler: { $text }
# An attachment's alt text and spoiler: the badge, the cover, a composer tile's menu and the Edit attachment dialog.
alt-badge = ALT
spoiler-cover = Spoiler
spoiler-reveal = Reveal spoiler
spoiler-attachment = Spoiler attachment
spoiler-attachment-remove = Remove spoiler
edit-attachment = Edit attachment
attachment-filename = Filename
attachment-alt = Alt text description
attachment-alt-hint = Describe this media for screen readers
attachment-spoiler = Mark as spoiler
edit-alt-text = Edit alt text
alt-text-updated = Alt text updated
alt-not-updated = Couldn't update the alt text. Please try again.
alt-not-updated-gone = This message no longer exists.
alt-not-updated-not-yours = You can't edit this message.
alt-not-updated-unavailable = Editing is temporarily unavailable. Please try again later.
# The tools over a hovered message, and its menu's pin.
react = React
reply = Reply
more-actions = More
more-options = More options
pin-message = Pin message
unpin-message = Unpin message
# A message's reactions: the way to add one, and a chip as a screen reader says it, one's own marked.
add-reaction = Add a reaction
react-with = React with { $emoji }
reaction-chip = { $emoji }: { $count } { $count ->
    [one] reaction
   *[other] reactions
}, press to add reaction
reaction-chip-yours = { $emoji }: { $count } { $count ->
    [one] reaction
   *[other] reactions
}, press to remove reaction
# The bar over the composer while replying: the words before the name, whether the author is mentioned, and its way
# out.
replying-to = Replying to
mention-author = Mention the author
mention-on = On
mention-off = Off
cancel-reply = Cancel reply
# The quoted line over a reply whose original is gone.
original-deleted = Original message was deleted
# The channel's pinned messages, from its header.
pinned-messages = Pinned messages
jump = Jump
unpin = Unpin
no-pins = Nothing is pinned here yet.
# The emoji picker: its search, the skin tone of its hands, its groups and the tones.
find-emoji = Find an emoji
skin-tone = Skin tone
emoji-groups = Emoji groups
emoji-recent = Recent
emoji-group-smileys = Smileys
emoji-group-people = People
emoji-group-nature = Nature
emoji-group-food = Food and drink
emoji-group-travel = Travel and places
emoji-group-activities = Activities
emoji-group-objects = Objects
emoji-group-symbols = Symbols
emoji-group-flags = Flags
tone-default = Default
tone-light = Light
tone-medium-light = Medium light
tone-medium = Medium
tone-medium-dark = Medium dark
tone-dark = Dark
no-emoji-match = No emoji match that.
# The composer's chooser after @, # and :, its groups and the notes beside @everyone and @here.
mentions = Mentions
chooser-members = Members
chooser-roles = Roles
chooser-everyone = Everyone
chooser-channels = Channels
everyone-note = Everyone who can see #{ $channel }
here-note = Everyone online who can see it
emoji-matching = Emoji matching :{ $query }
# Files: the composer's way to attach, its strip of files to send, a file's ways out and the drop over the channel.
attach-file = Attach a file
files-to-send = Files to send
cancel-upload = Cancel upload
remove-file = Remove { $name }
save-file = Save { $name }
drop-to-attach = Drop to attach
# In place of the words of a message that is files alone, where it is quoted on one line.
files-alone = Attachment
drop-note = Files go to #{ $channel }, up to { $most } each.
# Server settings › Emoji.
emoji = Emoji
upload-emoji = Upload emoji
emoji-note = Everyone on { $server } can use these in messages and reactions. PNG, JPEG or WebP, up to { $size }.
# The Emoji table's column of who added each.
emoji-added-by-head = Added by
rename-emoji = Rename :{ $name }:
delete-emoji = Delete :{ $name }:
emoji-name-rule = Use 2 to 32 letters, digits or underscores.
emoji-full = { $server } has { $most } emoji, the most a server holds. Delete one to upload another.
# A new emoji's name, typed once its picture is up.
name-emoji = Name the new emoji
# The confirmation before an emoji is deleted.
delete-emoji-title = Delete :{ $name }:?
delete-emoji-body = Messages and reactions that used it show :{ $name }: as text instead. This can't be undone.
delete-emoji-action = Delete emoji
# The confirmation before a link out of the app opens: its heading, its warning, the line before the address and the
# button that opens it.
external-link-warning = External link warning
leaving-chatkord = You are about to leave Chatkord
external-links-dangerous = External links can be dangerous. Be careful.
destination-url = Destination URL:
visit-site = Visit site
# The confirmation before a message is deleted: its heading, a line of what it says, and a note.
delete-message-title = Delete { $author }'s message?
delete-message-line = “{ $line }”
delete-message-note = This can't be undone.

# A list of names said together: a name after the ones before it.
list-comma = { $first }, { $rest }
# A person who is not signed in on any device, in their popover.
presence-offline = Offline
# The members column's two lists, by how many each holds.
members-online = Online — { $count }
members-offline = Offline — { $count }
# The channel header's toggle of the members column.
show-members = Show members
hide-members = Hide members
# The call header's button that shows the call's channel's messages beside it, or hides them.
show-call-chat = Show chat
hide-call-chat = Hide chat
# The grip on the edge of a call's chat column that resizes it.
call-chat-width = Chat width
# A moderation the server refused because the person was no longer in a call: their name.
not-muted-left = { $name } couldn't be muted for everyone: they left the call.
not-deafened-left = { $name } couldn't be deafened for everyone: they left the call.
not-taken-out-left = { $name } couldn't be taken out of voice: they left the call.
# The side pane's list of channels, for a screen reader.
channels-in-order = Channels, in the server's order
# A category's "+" in the side pane: its name.
create-channel-in = Create a channel in { $category }
# The items of a channel's and a category's menus.
edit-channel = Edit channel
rename-channel = Rename channel
delete-channel = Delete channel
create-category = Create category
rename-category = Rename category
delete-category = Delete category
# A text channel's name as a title says it.
rename-text-title = Rename #{ $name }
named-as = Will be named #{ $name }
delete-text-title = Delete #{ $name }?
delete-text-action = Delete #{ $name }
# What deleting a text channel takes with it.
delete-text-body = Its messages go with it. This can't be undone.
create-category-title = Create a category
category-example = New category
# The confirmation to delete a category: its name and how many channels it holds, which move to the top of the list.
delete-category-body = { $count ->
    [0] Delete the category "{ $name }"? Can't be undone.
    [one] Are you sure you want to delete the category "{ $name }"? The channel inside will be moved to the top of the channel list.
   *[other] Are you sure you want to delete the category "{ $name }"? All { $count } channels inside will be moved to the top of the channel list.
}
# Deleting a category on a server that deletes its channels with it: how many.
delete-category-takes = { $count ->
    [0] It holds no channels, so only its name goes.
    [one] Its channel and its messages are deleted too.
   *[other] Its { $count } channels and their messages are deleted too.
}
# A move of a channel or a category refused twice because the list changed meanwhile.
move-refused = The channel list changed. Try the move again.
# Making a channel: its kind, its category and who sees it or writes in it.
channel-kind = Kind
kind-of-channel = Kind of channel
kind-text = Text
kind-voice = Voice
kind-link = Link
url-label = URL
url-example = https://example.invalid
invalid-url = Invalid URL format.
category-label = Category
text-channel-example = new-channel
private-channel = Private channel
private-channel-line = Only the roles and members below, and the owner, see it.
who-can-see = Who can see it
read-only = Read-only
read-only-line = Everyone reads it; only the roles and members below, and the owner, write in it.
who-can-write = Who can write
add-role-or-member = Add a role or member
# This account, first in a list of who sees or writes in a channel.
you-listed = You
remove-target = Remove { $name }
find-a-member = Find a member
every-member-listed = Every member you can choose is listed.
# Server settings › Channels.
channels-drag-line = Drag a channel or a category, or press Alt and an arrow key, to change the order.
channel-name = Channel name
category-name = Category name
access = Access
you-stay = You stay in it as long as you're listed.
would-not-see = You would no longer see this channel.
advanced-permissions = Advanced permissions
# Text: the note above the advanced permissions.
advanced-line = Allow or deny a word in this channel for a role or a member. Inherit keeps what their roles give.
whose-words = Whose words
add-to-channel = Add to this channel
add = Add
remove = Remove
remove-from-channel = Remove { $name } from this channel
deny = Deny
inherit = Neutral (inherit)
allow = Allow
only-words-you-hold = You can change only the words you hold.
overwrite-refused = That change wasn't saved: you no longer hold Manage roles.
colour-refused = That color wasn't saved, so the old one is back.
channel-name-placeholder = general
category-name-placeholder = My category
channel-name-required = Channel name is required
topic = Topic
topic-placeholder = Add a topic to this channel
topic-too-long = Channel topic is too long.
topic-too-long-note = Shorten the topic and try again.
participant-limit = Participant limit
no-limit-infinite = ∞ No limit
channel-updated = Channel updated
access-overrides = Access overrides
add-override = Add override
search-roles-or-members = Search roles or members…
search-roles-or-members-name = Search roles or members
no-matches = No matches
remove-role-override = Remove role
remove-user-override = Remove user
access-base-note = Configure base access for this channel
access-role-note = Configure overrides for this role
access-member-note = Configure overrides for this member
remove-override = Remove override
# Text: in a channel's settings.
set-all-note = Use these buttons to quickly set all permissions.
search-permissions-ellipsis = Search permissions…
channel-access-updated = Channel access updated
channel-invites-note = Manage invite links for this channel.
create-invite = Create invite
no-invite-links = No invite links
# Text: in a channel's settings.
channel-no-invites = This channel doesn't have any invite links yet. Create one to invite people to this channel.
# Text: in a channel's settings.
channel-webhooks-note = Manage incoming webhooks that can post messages into this channel.
# Text: in a channel's settings.
channel-no-webhooks = There are no webhooks configured for this channel. Create a webhook to allow external applications to post messages.
edit-access-for = Edit access for { $name }
delete-channel-body = Are you sure you want to delete { $name }? This cannot be undone.
# The lock on a private channel's icon.
private-mark = Private
# A private channel's start, under its welcome.
private-channel-start = This is the start of the private #{ $channel } channel.
# The server holds as many categories as it may.
too-many-categories = There are already { $most } categories. Delete one first.
# A mute's duration, in the server's Notification settings and a channel's Mute menu.
mute-for15-minutes = For 15 minutes
mute-for1-hour = For 1 hour
mute-for8-hours = For 8 hours
mute-for24-hours = For 24 hours
mute-until-turned-on = Until I turn it back on
# Who is writing in a channel, under its composer.
one-typing = { $name } is typing…
two-typing = { $first } and { $second } are typing…
several-typing = Several people are typing…
# A server's Notification settings dialog and a channel's menus.
notification-settings = Notification settings
notification-settings-muted = Notification settings (muted)
notifications-from = Notifications from { $server }
mute-server = Mute { $server }
mute-server-note = No unread marks or notifications unless you're mentioned.
unmute-server = Unmute { $server }
# The dialog's Mute row's button, which opens its durations, and the same once muted.
mute-action = Mute
unmute-action = Unmute
notify-me-about = Notify me about
notify-all = All messages
notify-mentions = Only mentions
notify-mentions-note = @everyone, @here, your roles and you
notify-nothing = Nothing
suppress-everyone = Suppress @everyone and @here
suppress-roles = Suppress role mentions
mute-channel = Mute channel
unmute-channel = Unmute channel
use-server-default = Use server default
# A channel's row in the list, for a reader of the screen.
channel-unread = { $channel }, unread
# The name of a channel's title button on a phone: it opens the channel's details.
channel-details = Open channel details for { $channel }
# The same for a conversation's title button.
direct-message-details = Open direct message details for { $person }
unread-count = { $line }, { $count ->
    [one] 1 unread
   *[other] { $count } unread
}
channel-mentions = { $channel }, { $count ->
    [one] 1 mention
   *[other] { $count } mentions
}
channel-muted-mentions = { $channel }, muted, { $count ->
    [one] 1 mention
   *[other] { $count } mentions
}
# A call's header: its channel's messages beside it.
show-chat = Show chat
show-chat-unread = Show chat, unread messages
hide-chat = Hide chat
close-chat = Close chat
close-thread = Close thread
close-members = Close members
# An upload under way in the composer's strip: "4.1 of 12 MB".
upload-progress = { $sent } of { $size }
# A file card's note: its size, then its kind from its name's extension: "1.2 MB · PDF".
file-note = { $size } · { $kind }
# A pin's time in the pins panel: its day as the list's day lines say it, then the time: "Today · 21:06".
pinned-at = { $day } · { $time }
# A voice channel's composer, beside its call: its name, and what it shows while empty.
message-voice-channel = Message { $channel }
# The picture viewer's note: its size in pixels, then in bytes: "1600 × 1200 · 2.4 MB".
picture-note = { $dimensions } · { $size }
# The line in a channel's list over the first message not read when it was opened.
new-messages = New messages
# The mark on that line.
new-mark = New
# The picture viewer while the picture could not be had.
picture-not-fetched = This picture couldn't be loaded.
# The picture viewer's arrows over a message with more than one picture: the step's way.
previous-attachment = Previous attachment
next-attachment = Next attachment
# The side pane's two rows above the channels, and the lists they open.
threads = Threads
direct-messages = Direct messages
no-threads-yet = No threads yet
no-threads-body = Threads you start, reply in or are mentioned in show here.
# The empty state of a server with no category, in the pane and on the Channels page.
no-categories-yet = No categories yet
no-categories-body = Channels live in categories.
no-direct-messages-yet = No direct messages yet
no-direct-messages-body = Start one from a member's profile: click their name, then Message.
# The button on a member's popover that opens a conversation with them.
message = Message
# The composer's placeholder in a conversation: the other person's name.
message-person = Message @{ $name }
# An entry of a message's menu, and the header of the pane a thread opens in.
reply-in-thread = Reply in thread
thread = Thread
follow-thread = Follow thread
unfollow-thread = Unfollow thread
# A message's thread chip and a thread's row.
reply-count = { $count ->
    [one] 1 reply
   *[other] { $count } replies
}
# A time, said by the clock on the day it is, else by the day.
last-reply = last { $when }
# A preview that is this account's own.
you-colon = You:
# In place of the composer of a conversation whose other member is gone.
no-longer-here = { $name } is no longer on this server.
# Over the first message of a conversation.
conversation-start = Say hi to { $name }. Your DM starts here.
do-not-disturb = Do not disturb
# Settings › Notifications: do not disturb is the account's status; its note says whether it is on, and its button opens
# the status.
# The account's status, as its popover offers it and the account bar says it, and how long a status lasts.
status = Status
status-idle = Idle
status-invisible = Invisible
# How long a status lasts, as its submenu lists the choices.
status-until-changed = Until I change it
status-for-15-minutes = For 15 minutes
status-for-30-minutes = For 30 minutes
status-for-hour = For 1 hour
status-for-3-hours = For 3 hours
status-for-4-hours = For 4 hours
status-for-eight-hours = For 8 hours
status-for-24-hours = For 24 hours
# Under a status in its menu.
status-dnd-note = You won't receive notifications on desktop
status-invisible-note = You'll appear offline
# Under the status chosen while it has an end: a time today, else tomorrow's.
status-until = Until { $when }
status-until-tomorrow-at = Until tomorrow { $when }
# A desktop notification: its title names the writer and the server, or the writer alone in a conversation.
popup-title = { $author } in { $server }
popup-body-channel = #{ $channel } · { $text }
popup-body-direct = { $server } · direct message: { $text }
popup-body-thread = Thread in #{ $channel } · { $text }
# Message search: the header's field, named for the server, and the panel its results hang in.
search-messages = Search { $server }
search-results = Search results
search-count = { $count ->
    [one] { $count } result
   *[other] { $count } results
}
search-nothing = Nothing found for “{ $query }”.
# Text: what a search reaches, under its field.
search-finds = Search finds whole words and their starts in every channel and conversation you can read, and files by name.
search-failed = Search didn't answer.
search-waiting = Searching…
search-scope-current-server = Current server
search-scope-current-dm = Current DM
search-scope-all-servers = All servers
search-scope-all-dms = All DMs
search-scope-open-dms = Open DMs
search-scope-all-dms-servers = All DMs + servers
search-scope-open-dms-servers = Open DMs + servers
search-scope-label = Search scope: { $label }
search-unreached = Couldn't search { $servers }
search-unnarrowed-dms = Couldn't search only the DMs of { $servers }
search-unnarrowed-channels = Couldn't search only the channels of { $servers }
show-more = Show more
# Where a found message was written, when it is a reply in a thread.
search-in-thread = #{ $channel } › thread
# Link previews: the card above the composer while a draft's link is fetched, the card under a message, and the
# setting that turns them off.
remove-preview = Remove preview
preview-waiting = Getting a preview of { $host }…
open-preview = Open { $title }, { $host }
show-previews = Show a preview of links I send
# Text: the switch's hint.
show-previews-note = Chatkord opens a link from this device to read its title and picture when you type it. Everyone else sees what you sent.
# Server settings › Overview: the features an administrator may switch off, and what the server does about each.
features = Features
switch-conversations = Conversations
# Text: what a switch does.
switch-conversations-line = Members write to each other one to one.
# Text: what a switch does.
switch-threads-line = Replies to a message gather in a thread of its own.
switch-link-previews = Link previews
# Text: what a switch does.
switch-link-previews-line = A link sent shows its page's title and picture.
switch-search = Search
# Text: what a switch does.
switch-search-line = Messages and files, found from every page with Ctrl+F.
switch-welcome = Welcome note
# Text: what a switch does.
switch-welcome-line = A new member is greeted, and shown how to change their name.
switch-flexible-channel-names = Allow flexible text channel names
# Text: what a switch does.
switch-flexible-channel-names-line = Allow capital letters and spaces in text channel names. Off restricts names to lowercase with hyphens and underscores.
switches-note = A feature turned off is hidden for everyone, and the server refuses it.
branding = Branding
icon-label = Icon
upload-icon = Upload icon
server-name-label = Name
server-name-placeholder = My awesome server
banner-label = Banner
upload-banner = Upload banner
transfer-server-ownership = Transfer server ownership
# Text: on the server's Overview page.
transfer-ownership-note = Make another member the owner of this server. You cannot undo this.
transfer-ownership = Transfer ownership
server-updated = Server updated
transfer-ownership-counting = Transfer ownership ({ $seconds })
transfer-ownership-body = You are about to transfer ownership of this server to { STRONG($name) }. This action is { DANGER("irreversible") } and you will lose all owner privileges.
countdown = { $days }:{ $hours }:{ $minutes }:{ $seconds }
# Server settings › Overview › Hosting: where people reach the server, how much it keeps and how much it lets in.
hosting = Hosting
public-address = Public address
# Text: the field's hint.
public-address-line = Where people reach this server, with its port if it isn't 443. Invite links and calls use it.
public-address-empty = Calls wait for it: until it is set, no one can join a call.
public-address-refused = Write a host name or an address, then a port if it isn't 443.
hosting-files-line = An upload past either is refused.
hosting-attachment-max = Largest file
hosting-account-files-max = Per-person storage
no-limit = No limit
unit-mb = MB
whole-number = A whole number.
hosting-most = No more than { $most } MB.
hosting-least = At least { $least } MB.
hosting-within = No more than the per-person storage, { $most } MB.
# Server settings › Webhooks: an app that posts in one channel under its own name.
webhooks = Webhooks
new-webhook = New webhook
# Text: the note at the top of the page.
webhooks-line = A webhook lets an app such as Grafana or Home Assistant post in one channel. Anyone who has its URL can post with it.
webhook-name-head = Name
webhook-channel-head = Channel
webhook-made-by-head = Made by
webhook-made-head = Made
no-webhooks = No webhooks
# The Emoji table while the server has none.
no-emoji = No emoji yet. Upload one to give the server its own.
regenerate-url = Regenerate URL
delete-webhook = Delete webhook
new-webhook-line = It posts in one channel under its own name, marked as an app.
webhook-name-label = Name
webhook-channel-label = Channel
may-mention-everyone = May mention everyone
may-mention-everyone-line = Its posts may use @everyone and @here.
create-webhook = Create webhook
webhook-url = Webhook URL
webhook-url-once = Copy it now: it won't be shown again.
webhook-example = Server alerts
regenerate-webhook-body = The URL it has now stops working at once. You get a new one to paste into the app.
delete-webhook-body = The app can't post with it anymore. What it posted stays.
# The badge beside the name of an app's post.
app-badge = APP
# The dialogs about one webhook, by the name it posts under.
webhook-url-for = Webhook URL for { $name }
webhook-posts-in = Paste it into the app that posts. It posts in #{ $channel }.
# A webhook row's buttons as a screen reader names them.
regenerate-webhook-name = Regenerate the URL of { $name }
delete-webhook-name = Delete { $name }
regenerate-webhook-title = Regenerate the URL of { $name }?
delete-webhook-title = Delete { $name }?
# A webhook's post: the name its app gave.
webhook-posted-by = Posted by the webhook “{ $name }”
# An app's About, when the channel of the post is known.
webhook-posted-in = Posted by the webhook “{ $name }” in #{ $channel }.
# Search from every page of a server: the bar's hint, the layer and what it finds.
search-shortcut = Ctrl+F
search-start = Search messages and files
search-placeholder = Messages, and files by their names
search-field = Search messages
no-messages-found = No messages found.
no-files-found = No files found.
files-heading = Files
# The suggestions under the search field: a section's heading, a key's hint, a `has:` word's meaning, a day.
suggest-filters = Search filters
suggest-users = Users
suggest-dates = Date options
suggest-values = Values
suggest-recent = Recent searches
suggest-clear = Clear
hint-user = a user
hint-has = image, link, or file
hint-date = a date or date range
hint-channel = a channel
hint-pinned = true or false
value-image = an uploaded image file
value-link = a URL typed in the message text
value-file = any uploaded attachment
day-today = Today
day-yesterday = Yesterday
day-now = Now
jump-to = Jump to { $name }
found-file = { $size } · { $place } · { $day }
# A camera in a window of its own, and on its card while it is there.
camera-of = { $name }'s camera
camera-out = { $name }'s camera is in its own window
webhook-name-needed = Give it a name.
webhook-channel-needed = Choose a channel.

### How a measured number reads. A language sets its own separators, units and order; `$n` arrives already written
### with the group separator, so no message formats a number itself.

# Text: the mark between a whole part and its tenths.
figure-decimal = {"."}
# Text: the mark between every three digits of a whole number.
figure-group = {","}
figure-bits = { $n } bit/s
figure-kbits = { $n } kbit/s
figure-mbits = { $n } Mbit/s
figure-b = { $n } B
figure-kb = { $n } kB
figure-mb = { $n } MB
figure-gb = { $n } GB
figure-ms = { $n } ms
# A round trip too short for the engine to resolve.
figure-under-ms = under 1 ms
# Where nothing was measured.
figure-none = —
figure-percent = { $n }%
# A picture's size: its width by its height.
figure-dimensions = { $w } × { $h }
figure-fps = { $n } fps
# A picture's short side in pixels: 1080p.
figure-p = { $n }p
# A message's time on the clock, hour and minute each two digits.
figure-clock = { $hour }:{ $minute }{ $period }
# A time token, `T`: the clock to the second.
figure-clock-seconds = { $hour }:{ $minute }:{ $second }{ $period }
# Text: what follows a time before noon in a language that writes the clock in twelve hours; empty in one that writes
# it in twenty-four.
figure-am = {" AM"}
# Text: what follows a time from noon.
figure-pm = {" PM"}
# How much a draft holds of the most a message may.
figure-of-most = { $count } / { $most }

# Settings list.
app-settings = App settings
# The open server's account group.
your-account = Your account
edit-your-profile = Edit your profile
search-settings = Search settings
search-settings-placeholder = Search settings…
no-settings-found = No settings found
# Text: under "No settings found".
no-settings-found-hint = Try searching for something like "theme", "notifications", or "privacy"
settings-found = Found { $results ->
    [one] { $results } result
   *[other] { $results } results
} in { $pages ->
    [one] { $pages } category
   *[other] { $pages } categories
}
settings-matches = { $count ->
    [one] { $count } match
   *[other] { $count } matches
}
# Beyond what a row lists: chips in the settings search, faces in the rail's tooltip.
more-count = +{ $count }
open-page = Open
go-back = Go back
unsaved-changes = You have unsaved changes.
reset = Reset
save-changes = Save changes
bans = Bans
expressions = Expressions
integrations = Integrations
back-to-settings = Back to settings
back-to-roles = Back to roles
back-to-overrides = Back to overrides
permissions = Permissions
channel-settings = Channel settings
category-settings = Category settings
edit-category = Edit category
whats-new = What's new
submit-feedback = Submit feedback
opens-in-browser = Opens in your browser
click-to-copy = Click to copy
licences = Licenses
# The footer's lines.
channel-stable = Stable
channel-dev = Dev
desktop-build = { $channel } Desktop { $version }
protocol-line = Protocol { $protocol }
system-line = { $name } { $version } ({ $arch })
server-build-line = { $server } { $build }
# Page names.
profile = Profile
themes = Themes
chat = Chat
accessibility = Accessibility
linux-app = Linux app
windows-app = Windows app
desktop-app = Desktop app
advanced = Advanced
# Profile.
profile-customization = Profile customization
# Text: under the Profile customization heading.
profile-customization-note = Edit your profile appearance and see a live preview
# Over the card that shows the profile as it would be saved.
profile-preview = Profile preview
display-name = Display name
avatar = Avatar
change-avatar = Change avatar
remove-avatar = Remove avatar
accent-color = Accent color
pronouns = Pronouns
change-banner = Change banner
remove-banner = Remove banner
about-me = About me
# Text: on the profile page.
about-me-placeholder = Doc, I'm from the future. I came here in a time machine that you invented. Now, I need your help to get back to the year 1985.
about-me-note = You can use links, emoji, and Markdown.
about-me-too-long = About me is too long
# Text: under About me, after the line above.
about-me-too-long-note = Shorten your about me and try again.
profile-updated = Profile updated
banner-too-large = Banner file is too large. Choose a file smaller than { $size }.
# Account.
sign-in-details = Sign-in details
danger-zone = Danger zone
delete-account = Delete account
delete-account-note = Permanently delete your account on { $server }. This action cannot be undone.
# Appearance.
theme-moved = You can pick a dark or light theme in "Themes".
app-zoom-level = App zoom level
reset-zoom = Reset zoom
chat-font-size = Chat font size
reset-font-size = Reset font size
reset-spacing = Reset spacing
pixel-figure = { $px }px
# Themes.
base-theme = Base theme
dark-theme = Dark theme
light-theme = Light theme
theme-system-short = System theme
use-dark-theme = Use dark theme
use-light-theme = Use light theme
# Text: the System circle's tooltip while the system prefers dark.
system-dark-theme = System: dark theme (automatically sync with your system's dark/light preference)
# Text: the same while it prefers light.
system-light-theme = System: light theme (automatically sync with your system's dark/light preference)
# Notifications.
general = General
enable-desktop-notifications = Enable desktop notifications
# Text: under it.
enable-desktop-notifications-note = Uses the OS notification center. For per-channel/per-server controls, right-click a server icon and open notification settings.
sounds = Sounds
# Chat.
link-previews = Link previews
# Voice & video.
audio = Audio
input-and-output = Input and output
input-device = Input device
output-device = Output device
input-volume = Input volume
reset-slider = Reset slider to default value
automatic-gain-control = Automatic gain control
automatic-gain-control-note = Evens out your mic volume so you are not too quiet.
suppression-none = None
# What an invite's role field shows while it gives no role beside the default one.
role-none = None
# Under an invite's channel in the server's list: what kind of channel it is.
no-category = No category
suppression-webrtc = WebRTC
mic-test = Mic test
start-mic-test = Start mic test
stop-mic-test = Stop mic test
video = Video
camera-quality = Camera quality
# Accessibility.
motion = Motion
sync-reduced-motion = Sync reduced motion setting with system
# Text: under it.
sync-reduced-motion-note = Use this device's system reduced motion preference, or customize it below.
reduce-motion = Reduce motion
reduce-motion-note = Disable animations and transitions throughout the app.
reduce-motion-synced = Disable animations and transitions. Currently controlled by your system setting.
# Language.
interface-language = Interface language
interface-language-select = Select interface language
# Linux app / Windows app.
desktop-window = Desktop window
launch-at-login = Launch Chatkord at login
start-minimized-note = When launched at login, start in the system tray instead of opening the window
# Advanced.
advanced-desktop = Desktop
disable-automatic-updates = Disable automatic updates
# Text: search words.
search-sign-in-details = Account, Password, Credentials, Login, Change password
# Text: search words.
search-danger-zone = Delete account, Close account, Account removal, Permanent deletion, Leave
# Text: search words.
search-theme = Theme, Dark mode
# Text: search words.
search-app-zoom-level = Zoom, Scale, App zoom, Interface size, Display scaling
# Text: search words.
search-messages-page = Messages, Display, Font, Size, Text size, Chat font, Spacing, Gap, Space between, Message spacing, Message groups
# Text: search words.
search-base-theme = Theme, Dark mode, Light mode, Dark, Light, Color scheme, System theme
# Text: search words.
search-notifications-general = Notifications, Desktop, Alerts, Popup, Toast, Notify
# Text: search words.
search-sounds = Sounds, Audio, Notification sound, Alert sound, Mute, Message sound, Sound effect, New message, Mute sounds, Silence, Quiet, Deafen
# Text: search words.
search-chat-display = Link previews, Website previews, Previews, Links, URL preview, Link preview
# Text: search words.
search-audio = Audio, Voice, Microphone, Mic, Input, Input device, Device, Speaker, Output, Output device, Headphones, Volume, Input volume, Noise, Suppression, Noise suppression, Echo, Echo cancellation, Background noise, Mic test, Microphone test
# Text: search words.
search-video = Camera, Webcam, Video, Camera preview, Camera test, Camera quality, Resolution, Frame rate
# Text: search words.
search-motion = Motion, Animation, Reduced motion, Accessibility, Animations, Sync motion, Sync reduced motion, System motion, System reduced motion, Prefers reduced motion
# Text: search words.
search-language = Language, Locale, Translation
# Text: search words.
search-desktop-window = Startup, Login, Autostart, Tray, System tray, Minimized, Close
# Text: search words.
search-advanced-desktop = Updates, Automatic updates, Debug, Report
# On one's own card as previewed: the tooltip of its Message button, which cannot be pressed.
cant-message-yourself = You can't message yourself
# On a member's card: the button that opens their whole profile.
view-full-profile = View full profile
# On a member's card and profile: above the day their account was made here.
member-since = Member since
# On a member's card: the label above the voice channel they are in.
in-voice = In voice
# Text: under Roles on a card, for a member with none but the default.
no-roles = This user has no roles in this server.
# On a member's card and profile: the button that writes a private note on them, when there is none.
add-note = Add note
# On a member's card and profile: the button that changes the note, when there is one.
edit-note = Edit note
# In the empty note field of a member's profile.
note-placeholder = Click to add a note
# In the empty note field of a member's mobile sheet.
note-tap-to-add = Tap to add a note
# The label over the note field of a member's mobile sheet.
note-private-label = Note (only visible to you)
# Beside the note's name on a member's card and profile.
note-only-you = (only visible to you)
# A member's profile dialog: the button that opens its menu of more actions.
more-actions-profile = More actions
# A member's menu and a profile's More menu: puts their id on the clipboard.
copy-user-id = Copy user ID
# The toast after Copy user ID.
user-id-copied = User ID copied
# One's own popover over the account bar: puts the account's username on the clipboard.
copy-username = Copy username
# The toast after Copy username.
copied-to-clipboard = Copied to clipboard
# A member's menu: the slider that sets how loud this device plays them.
user-volume = User volume
# The footer button of the account's own card and profile.
edit-profile = Edit profile
# A day said short, as a member's "Member since" gives it: the day of the month, the month from 1 and the year.
since-day = { $day } { $month ->
    [1] Jan
    [2] Feb
    [3] Mar
    [4] Apr
    [5] May
    [6] Jun
    [7] Jul
    [8] Aug
    [9] Sept
    [10] Oct
    [11] Nov
   *[12] Dec
} { $year }
crop-avatar = Crop avatar
crop-server-icon = Crop server icon
crop-profile-banner = Crop profile banner
crop-banner = Crop banner
save-avatar = Save avatar
save-icon = Save icon
save-banner = Save banner
skip-cropping = Skip cropping
crop-zoom = Zoom
crop-height = Height
rotate-clockwise = Rotate clockwise
# Under the crop dialog's title for an avatar; `side` is the least square's side in pixels.
crop-avatar-description = Drag to reposition your avatar and use the scroll wheel or pinch to zoom. The recommended minimum size is { $side }×{ $side } pixels.
# Under the crop dialog's title for a server icon; `side` is the least square's side in pixels.
crop-icon-description = Drag to reposition your server icon and use the scroll wheel or pinch to zoom. The recommended minimum size is { $side }×{ $side } pixels.
# Under the crop dialog's title for a banner: its least size in pixels and its aspect, `across`:`down`.
crop-banner-description = Drag to reposition your banner and use the scroll wheel or pinch to zoom. The recommended minimum size is { $width }×{ $height } pixels ({ $across }:{ $down }).
# A picture cropped and not sent: it was read and could not be cut to the crop, said for
# each kind, and for a kind with no words of its own.
crop-avatar-failed = Failed to crop avatar. Try again.
crop-icon-failed = Failed to crop icon. Try again.
crop-banner-failed = Failed to crop banner. Try again.
crop-failed = Couldn't crop image.

# The servers rail and the Home tile, for a screen reader and the pointer.
servers-sidebar = Servers sidebar
# The Home tile's tooltip.
direct-messages-tip = { $count ->
    [one] { $count } unread DM
   *[other] { $count } unread DMs
}
mark-all-dms-read = Mark all DMs as read
show-inline-dms = Show inline DM list
collapse-inline-dms = Collapse inline DM list
show-dm-count-collapsed = Show unread DM count when collapsed
# The mark over a tile that holds unread messages.
new-pill = New
# Lowercase fragments a screen reader adds after a tile's name.
rail-selected = selected
rail-unread = unread
rail-muted = muted
rail-voice-activity = voice activity
rail-unavailable = temporarily unavailable
# A folder of servers on the rail: its name for a screen reader, the tooltip's collapse line, and a name made of its first servers'.
rail-expanded = expanded
rail-collapsed = collapsed
folder-named = { $name } folder
folder-unreached = { $names }: temporarily unavailable
folder-collapse = Collapse { $name }
folder-names-two = { $first } and { $second }
folder-names-three = { $first }, { $second }, and { $third }
# A folder's menu and its settings dialog.
folder-settings = Folder settings
folder-name = Folder name
folder-colour = Folder color
delete-folder = Delete folder
# A tile's tooltip while its server is muted until a time.
muted-until = Muted until { $when }
rail-down = Something went wrong. We're working on it.
# A server's tooltip: how many are online, and how many it has.
online-count = { $count } online
member-count = { $count ->
    [one] { $count } member
   *[other] { $count } members
}
# The user panel under the rail and the pane.
user-settings = User settings
user-controls = User controls
open-user-menu-for = Open user menu for { $name }
mute-microphone = Mute microphone
unmute-microphone = Unmute microphone
deafen-yourself = Deafen yourself
undeafen-yourself = Undeafen yourself
# The custom status: its dialog, its field and when it clears.
set-custom-status = Set a custom status
set-your-status = Set your status
whats-happening = What's happening?
# Beside the field: how many characters it holds of the most it takes.
status-length = { $count }/{ $most }
choose-an-emoji = Choose an emoji
change-emoji = Change emoji
clear-custom-status = Clear custom status
clear-after = Clear after
dont-clear = Don't clear
# A duration's choice, with the moment it clears: "24 hours (tomorrow at 21:06)". `when` is today, tomorrow or other.
clear-after-at = { $label } ({ $when ->
    [today] today
    [tomorrow] tomorrow
   *[other] { day-month }
} at { $time })
update-my-status = Update my status
# A duration as the custom status offers it standalone.
after-15-minutes = 15 minutes
after-30-minutes = 30 minutes
after-1-hour = 1 hour
after-3-hours = 3 hours
after-4-hours = 4 hours
after-8-hours = 8 hours
after-24-hours = 24 hours
after-3-days = 3 days
# The call card above the user panel.
in-voice-chat = In voice chat
connecting-dots = Connecting...
disconnected = Disconnected
# The call card's button that leaves the call, and what its camera and share buttons say while the call is not yet joined.
disconnect = Disconnect
waiting-for-connection = Waiting for connection...
# A rail tooltip's line for a server or a conversation muted with no end.
muted-tip = Muted
# A rail tile's mention badge, for a screen reader.
mention-count = { $count ->
    [one] { $count } mention
   *[other] { $count } mentions
}
# The keys a tooltip's shortcut is shown as.
key-ctrl = Ctrl
key-shift = Shift
ping = Ping: { $ms }ms
audio-processing-focused = Audio processing (focused voice)
audio-processing-raw = Audio processing (direct input, raw)
turn-off-camera = Turn off camera
share-your-screen = Share your screen
configure-or-end-share = Configure or end screen share
# A failed join: what its toast says.
voice-connect-failed = Couldn't connect to voice. Please try again.
# The card's line: the server, then the voice channel.
call-place = { $server } / { $channel }
# The mobile bottom bar and the pages it opens.
primary-navigation = Primary navigation
tab-home = Home
tab-voice = Voice
tab-you = You
set-status = Set status
# The You page: its picture, which opens the status sheet, and its cog.
open-avatar = Open avatar
open-settings = Open settings
online-status = Online status
custom-status = Custom status
favourites = Favorites
# The quick switcher finds the Favorites entry by these too.
quick-favourites-short = Fav
quick-favourites-starred = Starred
add-to-favourites = Add to favorites
remove-from-favourites = Remove from favorites
added-to-favourites = Added to favorites
removed-from-favourites = Removed from favorites
collapse-category = Collapse category
expand-category = Expand category
favourites-welcome-title = Welcome to favorites
# Text: the sentence under the welcome heading.
favourites-welcome-body = Your personal space for quick access to channels, DMs, and groups you love. Press the star on any channel to add it here.
favourites-empty-label = Empty favorites
favourites-unreachable = { $server } can't be reached right now.
# The quick switcher on Ctrl+K: its field, its sections, its prefixes and its words when nothing fits.
quick-switcher = Quick switcher
quick-switcher-open = Open quick switcher
quick-switcher-search = Quick switcher search
quick-switcher-placeholder = Search for channels, people, or servers
quick-previous-channels = Previous channels
quick-mentions = Mentions
quick-unread-channels = Unread channels
quick-no-matches = No matches found
quick-no-matches-hint = Try a different name or use @ / # / ! / * prefixes to filter results.
quick-start-with = Start searches with
quick-narrow-down = to narrow down results.
quick-tip-people = People
quick-tip-text = Text channels
quick-tip-voice = Voice channels
quick-tip-servers = Servers
quick-searching-all = Searching all users
quick-searching-text = Searching text channels
quick-searching-voice = Searching voice channels
quick-searching-servers = Searching servers
quick-searching-members = Searching members of { $server }
quick-go-to-message = Go to message
quick-unreached = Not connected: { $servers }

# Favourites: a favourite's, a category's and the list's menus, and their dialogs.
change-nickname = Change nickname
nickname = Nickname
channel-nickname-placeholder = Channel nickname
open-in-server = Open in server
move-to = Move to
uncategorized = Uncategorized
add-channel = Add channel
hide-muted-channels = Hide muted channels
channel-removed-from-favourites = Channel removed from favorites
add-favourite-channels-title = Add favorite channels
search-channels = Search channels
select-a-server = Select a server
choose-a-server = Choose a server
unknown-server = Unknown server
no-channels-available = No channels available
open-favourites-menu = Open favorites menu

quick-clear-input = Clear search input

copy-channel-link = Copy channel link
channel-link-copied = Channel link copied
open-link = Open link
copy-link = Copy link
link-copied = Link copied to clipboard

mark-as-read = Mark as read
view-profile = View profile
# A category's menu: folds, the whole list's, and a channel's copy.
collapse-all-categories = Collapse all categories
expand-all-categories = Expand all categories
duplicate-channel = Duplicate channel
# The line under the duplicate dialog's name field, for a text channel.
duplicate-note = The new channel will reuse the permissions from #{ $name }.
# The same, for a voice channel, which also keeps its user limit.
duplicate-voice-note = The new voice channel will reuse the permissions and user limit from #{ $name }.
# A server's menu: its mute; a category's menu: its mute; Home's and a folder's read.
mute-server-item = Mute server
unmute-server-item = Unmute server
mute-category = Mute category
unmute-category = Unmute category
mark-all-servers-read = Mark all servers as read
mark-folder-as-read = Mark folder as read
# The phone's channel sheet: its quick action and tabs, its sections' name and the topic's fold.
search-action = Search
pins = Pins
channel-details-sections = Channel details sections
expand-channel-topic = Expand channel topic
collapse-channel-topic = Collapse channel topic
text-channel = Text channel
# A conversation sheet's people: after the account's own name.
you-marked = (you)

# What the notice bar offers when it has a link.
learn-more = Learn more
# Server settings About: the section that posts the notice everyone sees.
notice-section = Notice
# Text: Server settings About: the line under its Notice heading.
notice-line = A short message shown to everyone in the app, such as planned maintenance. It appears from the start time until the end time, and people can dismiss it.
# Server settings About: the notice's message field.
notice-message = Message
# Text: Server settings About: the notice's message shown as a placeholder.
notice-placeholder = We are upgrading the server on Saturday at 10:00. Expect about 15 minutes of downtime.
# Server settings About: the notice's link field.
notice-link = Link (optional)
# Server settings About: the button that takes the notice away, at once.
notice-remove = Remove the notice
# Server settings About: the button that sends the notice whole.
notice-save = Save notice
# The toast that says the server took the notice.
notice-saved = Notice saved
# Server settings About: what a link that is not https says under its field.
notice-link-https = Use an https:// link.
