# Homy — Parental Control sub-application

## 1. Project context

Homy is an existing household management application that centralizes various aspects of everyday family life, including:

- Photo galleries
- Money management
- Contacts
- Calendars
- Shopping lists
- Documents
- Other household management features

I want to introduce a new sub-application called **Parental Control** within Homy.

The main objective is to allow parents to give their children connected devices while maintaining control over what they can access, when they can access it, how long they can use it, and whether they are physically safe.

The core proposition is:

> Give your child a connected device without giving them unrestricted access to the digital world.

This should not become an overly complicated parental control platform or a surveillance application.

The experience should be simple enough for ordinary parents to configure a child's device within a few minutes, while providing more precise configuration options for parents who need them.

---

## 2. Inspect the existing project first

Before implementing anything, inspect the existing Homy repository and understand:

- Project architecture and technology stack.
- Application and sub-application structure.
- Frontend and backend architecture.
- Existing database models and persistence mechanisms.
- Authentication and authorization.
- Household and household member management.
- Existing roles and permissions.
- UI components and design system.
- Navigation patterns.
- State management.
- API conventions.
- Notification infrastructure.
- Calendar infrastructure.
- Background jobs and synchronization mechanisms.
- Mobile and desktop application architecture, if already present.
- Testing conventions.
- Coding standards and project-specific instructions.

Reuse existing infrastructure, components, utilities and conventions wherever possible.

Do not introduce a separate authentication system, household management system, design system or backend if Homy already provides these capabilities.

Do not assume or invent details about the existing repository.

The Parental Control sub-application must feel like a natural part of Homy.

---

## 3. Product philosophy and user experience

Organize the sub-application around four fundamental concepts:

- **Access:** What can my child access?
- **Time:** How long can my child access it?
- **Schedule:** When can my child access it?
- **Safety:** Where is my child, and are they somewhere safe?

Device management, access requests and protection diagnostics should support these four concepts without unnecessarily complicating the main navigation.

### 3.1 Simplicity first

Use progressive disclosure throughout the application.

By default, display only the most relevant options.

More advanced settings should be accessible when needed, without overwhelming parents during initial configuration.

Prefer:

- Clear terminology.
- Sensible defaults.
- Reusable presets.
- Simple toggles.
- Visual schedules.
- Human-readable rule summaries.
- Contextual explanations.
- Minimal configuration steps.
- Inline editing where appropriate.
- Consistent components across the sub-application.

Avoid:

- Complex rule builders as the primary interface.
- Technical networking terminology in ordinary settings.
- Excessive configuration screens.
- Large numbers of overlapping options.
- Unnecessary abstractions.
- Surveillance-oriented functionality.

### 3.2 Progressive configuration

The application should provide three levels of configuration:

1. **Quick setup:** Apply a recommended preset and make a few essential choices.
2. **Standard configuration:** Customize applications, websites, time allowances, schedules and safety settings.
3. **Advanced configuration:** Configure individual days, multiple time periods, device-specific overrides and more precise restrictions.

These are levels of complexity, not separate products or subscription tiers.

Parents should be able to move naturally between them.

---

## 4. Configuration hierarchy

Parental control must be **child-centric rather than device-centric**.

Parents configure rules for a child, and those rules automatically apply to all devices associated with that child, wherever supported.

Use the following conceptual hierarchy:

```text
Household
├── Shared presets
├── Default safety settings
├── Shared safe zones
│
├── Child A
│   ├── Access configuration
│   ├── Time allowances
│   ├── Weekly schedule
│   ├── Safety configuration
│   ├── Temporary exceptions
│   ├── iPhone
│   ├── iPad
│   └── Apple Watch
│
└── Child B
    ├── Access configuration
    ├── Time allowances
    ├── Weekly schedule
    ├── Safety configuration
    ├── Temporary exceptions
    ├── Android phone
    └── Windows computer
```

### 4.1 Household level

The household level contains shared resources and optional defaults.

These include:

- Reusable access presets.
- Reusable schedule templates.
- Default content protection settings.
- Common website restrictions.
- Shared safe zones such as home or school.

Parents should be able to reuse these resources across multiple children.

Household defaults should be optional and clearly distinguishable from child-specific settings.

### 4.2 Child level

The child level is the primary configuration level.

Each child must have their own:

- Access mode.
- Approved applications.
- Restricted applications.
- Approved websites.
- Restricted websites.
- Content protection settings.
- Daily time allowances.
- Application-specific time limits.
- Weekly schedule.
- Bedtime.
- Access profiles.
- Temporary exceptions.
- Location settings.
- Safe zone assignments.
- Notification preferences.

Parents should spend most of their time configuring this level.

Changes to a child's configuration should automatically synchronize to all applicable devices.

### 4.3 Device level

Devices inherit their child's configuration by default.

Allow optional device-specific overrides.

For example:

- An iPhone may allow communication and selected entertainment applications.
- An iPad may allow educational applications and games.
- A school laptop may allow educational applications and websites only.
- An Apple Watch may primarily provide communication and location tracking.

Device-specific overrides must be an advanced option, not a mandatory configuration step.

Provide a clear distinction between:

- Inherited settings.
- Customized settings.
- Unsupported settings.
- Mandatory safety restrictions.

Allow parents to reset a device's overrides and restore inherited child settings.

Device overrides must not bypass mandatory safety restrictions.

### 4.4 Preset inheritance

Shared presets should be reusable without creating unexpected changes across children.

When applying or editing a preset, clearly distinguish between:

- Applying a copy of a preset to a child.
- Linking a child to a shared preset.
- Updating a shared preset used by multiple children.

Avoid silently changing multiple children's restrictions when a parent intends to modify only one child.

Use the simplest understandable inheritance model that fits Homy's architecture.

---

## 5. Supported platforms

The long-term objective is to support children's devices across:

- iOS
- iPadOS
- Android
- macOS
- Windows
- Apple Watch, particularly watches configured for children
- Other compatible smartwatches where technically feasible

The main Homy application should serve as the centralized parental management interface.

Children's devices must use appropriate native operating-system capabilities to enforce restrictions.

Before choosing an implementation architecture, investigate the official APIs, permissions, entitlements, distribution requirements and limitations of each platform.

Determine whether the best architecture is:

- The existing Homy application with a dedicated child mode.
- A separate lightweight Homy Kids companion application.
- Native background services or extensions.
- A combination of these approaches.

Choose the simplest architecture that provides reliable enforcement and fits the existing Homy codebase.

Do not assume that every feature can be implemented identically across platforms.

Prioritize reliable support on individual platforms rather than superficial support everywhere.

### 5.1 Platform capability matrix

Establish and maintain a capability matrix covering:

- Application allowlisting.
- Application blacklisting.
- Website allowlisting.
- Website blacklisting.
- Content filtering.
- Screen time monitoring.
- Time limit enforcement.
- Scheduled restrictions.
- Remote pause.
- Offline enforcement.
- Installation restrictions.
- Uninstallation protection.
- Location tracking.
- Background location updates.
- Geofencing.
- Battery reporting.
- Protection diagnostics.

For each platform and capability, distinguish between:

- Fully supported.
- Partially supported.
- Supported with additional permissions.
- Supported only on managed or specially provisioned devices.
- Requiring a special entitlement.
- Requiring additional native development.
- Unsupported.

The UI must adapt to actual device capabilities.

Never display an unsupported restriction as successfully enforced.

---

## 6. Children and device management

Reuse existing Homy household members as the foundation for child profiles.

Do not create a separate identity system for children.

Authorized parents or guardians must be able to:

- Enable parental controls for a household member.
- Pair one or multiple devices with that child.
- View paired devices.
- Configure restrictions remotely.
- Remove or revoke paired devices.
- View the current protection status of each device.

Support device pairing through a QR code or a temporary pairing code.

Pairing credentials must be temporary, single-use and securely generated.

### 6.1 Device information

Each paired device should expose relevant information where available:

- Device name.
- Device type.
- Operating system.
- Operating system version.
- Battery level.
- Last synchronization.
- Online or offline status.
- Current access profile.
- Current protection status.
- Supported parental control capabilities.
- Missing or revoked permissions.

### 6.2 Protection status

Clearly distinguish between:

- Protected.
- Partially protected.
- Protection disabled.
- Missing permissions.
- Pending configuration.
- Offline.
- Unsupported capability.

A device being offline does not necessarily mean that its locally configured restrictions are inactive.

Display the last confirmed protection state and when it was confirmed.

Parents must be able to understand whether their configuration has actually been applied.

### 6.3 Multiple guardians

Multiple authorized guardians should be able to manage the same child's configuration.

Reuse Homy's existing household roles and permissions.

Only authorized guardians should be able to change restrictions, approve requests or access protected location information.

---

## 7. Access management

Access management is the most important feature of the sub-application.

Parents must be able to decide exactly which applications and websites their children can access.

### 7.1 Access modes

Provide two simple access modes.

#### Restricted access

This should be the recommended starting mode for younger children.

Only explicitly approved applications and websites are accessible.

Everything else should be restricted by default, subject to operating-system capabilities and essential system functions.

New applications and websites should not automatically become accessible.

#### Filtered access

This mode is intended for older children who require more independence.

Applications and websites are generally accessible unless explicitly restricted or blocked by enabled content protection settings.

Parents should be able to switch between these modes.

Clearly communicate what each mode means and what can actually be enforced on the child's devices.

### 7.2 Application access

Parents must be able to:

- View or select applications available on a child's device, where supported.
- Approve specific applications.
- Block specific applications.
- Configure application allowlists.
- Configure application blacklists.
- Restrict application categories where supported.
- Define applications that are always available.
- Restrict newly installed applications where supported.
- Require parental approval for new applications where supported.

Use native application selection interfaces where required by the operating system.

For example, a parent should be able to give a child access only to:

- Phone
- Messages
- Camera
- Maps
- Homy
- Selected educational applications
- Selected games

All other nonessential applications should remain restricted in Restricted access mode.

Do not assume that applications can always be identified using ordinary package names or bundle identifiers. Some platforms use privacy-preserving application tokens.

### 7.3 Website access

Parents must be able to:

- Approve specific websites or domains.
- Block specific websites or domains.
- Configure a website allowlist.
- Configure a website blacklist.
- Add or remove websites easily.
- Enable adult content protection.
- Enable malware and phishing protection.

Where technically supported, provide optional filtering categories such as:

- Adult content
- Gambling
- Violence
- Dating
- Social media

Allow optional SafeSearch enforcement and YouTube Restricted Mode where reliable platform mechanisms exist.

Website filtering should apply across supported browsers and applications whenever technically possible.

Clearly distinguish between:

- Domain-level filtering.
- Browser-specific filtering.
- System-wide filtering.
- Content-category filtering.

Do not claim that DNS filtering can inspect or reliably restrict every individual page, encrypted connection or in-app content.

In Restricted access mode, validate that unapproved websites are genuinely inaccessible through supported browsing paths.

Consider embedded browsers, alternate browsers and network configuration changes when assessing enforcement coverage.

If an operating system cannot provide reliable website allowlisting, explicitly communicate this limitation.

### 7.4 Essential access

Preserve essential device functionality and emergency communication.

Parents should be able to define always-available applications.

Examples include:

- Emergency calling
- Communication with parents
- Maps
- Medical or accessibility applications
- Homy

Do not interfere with operating-system emergency functions.

Clearly distinguish mandatory system exceptions from applications that parents voluntarily exclude from restrictions.

---

## 8. Time management

Time management should be simple and optional.

A parent should be able to configure access restrictions without being required to configure screen time limits.

### 8.1 Daily allowance

Allow parents to define a maximum daily screen time or entertainment allowance.

Provide convenient presets such as:

- No allowance
- 30 minutes
- 1 hour
- 1 hour 30 minutes
- 2 hours
- 3 hours
- Unlimited
- Custom duration

Allow different allowances for:

- Weekdays
- Weekends
- Individual days

Clearly define which applications consume the allowance.

Essential or educational applications may be excluded from the general entertainment allowance.

### 8.2 Per-application limits

Optionally allow parents to configure time limits for specific applications.

For example:

- YouTube: 30 minutes per day.
- Games: 1 hour per day.
- Educational applications: unlimited.
- Phone and Messages: always available.

Support application-category limits where technically feasible.

Keep these options under advanced time settings.

### 8.3 Multiple devices

Investigate whether a shared screen time allowance across multiple devices can be implemented reliably.

If supported, allow parents to choose between:

- An independent allowance per device.
- A shared allowance across the child's devices.

A child should not be able to automatically obtain a new allowance simply by switching devices when shared allowances are enabled.

Account for offline devices, concurrent usage and synchronization delays.

Do not promise perfectly synchronized cross-device limits if the underlying platforms cannot guarantee them.

### 8.4 Additional time

Allow parents to grant temporary additional time using convenient actions:

- 5 minutes
- 15 minutes
- 30 minutes
- 1 hour
- Custom duration

Children should receive a warning before their available time expires.

When the allowance is exhausted, restrict the relevant applications while preserving essential access.

### 8.5 Remote pause

Provide a prominent action allowing parents to temporarily pause nonessential access.

Allow the parent to choose:

- Until manually resumed.
- For a specified duration.
- Until the next scheduled access period.

The application must distinguish between a requested pause and a pause that has been confirmed by the child's device.

---

## 9. Reusable access profiles and presets

Introduce reusable access profiles.

A profile defines what a child can access during a particular situation or period.

Profiles should prevent parents from having to configure the same applications and websites repeatedly for every day or schedule.

An access profile can contain:

- Access mode.
- Approved applications.
- Restricted applications.
- Approved websites.
- Restricted websites.
- Content protection settings.
- Optional application or category time limits.
- Applications excluded from time allowances.
- Essential applications.

Profiles should inherit the child's default configuration unless explicitly customized.

Provide initial editable presets.

### 9.1 First device

Designed for younger children receiving their first connected device.

- Restricted access mode.
- Essential communication applications.
- Parent-approved educational and entertainment applications.
- Approved websites only.
- Suggested daily entertainment allowance.
- Bedtime restrictions.

### 9.2 School

Designed for school hours.

- Essential communication applications.
- Approved educational applications.
- Approved educational websites.
- Entertainment restricted.

### 9.3 Homework

Designed for homework periods.

- Educational applications.
- Calculator, notes and research tools.
- Approved research websites.
- Entertainment restricted.

### 9.4 Free time

Designed for recreational periods.

- Parent-approved applications.
- Parent-approved websites.
- Entertainment allowed within the configured time allowance.

### 9.5 Family time

Designed for meals and family activities.

- Essential communication.
- Selected practical applications.
- Entertainment restricted.

### 9.6 Bedtime

Designed for sleeping hours.

- Essential and emergency communication.
- Nonessential applications restricted.
- Entertainment and general browsing restricted.

### 9.7 Safety only

Designed for older children who need fewer restrictions.

- Filtered access mode.
- Adult content protection.
- Malicious website protection.
- Optional location sharing and safe zones.
- No mandatory screen time limit.

### 9.8 Custom profiles

Parents should be able to:

- Apply a preset during onboarding.
- Modify a preset.
- Create a custom profile.
- Duplicate a profile.
- Rename a profile.
- Reuse profiles across children and devices.
- Archive unused profiles.

These presets must be suggestions, not rigid age-based policies.

Do not automatically apply a restrictive preset without parental confirmation.

---

## 10. Weekly schedules

Weekly scheduling is a core feature of Homy Parental Control.

Schedules must primarily be configured per child and inherited by their devices.

Parents must be able to configure different rules depending on the day of the week and the time of day.

For example:

- Monday, Tuesday, Thursday and Friday are regular school days.
- Wednesday afternoon is free.
- Saturday and Sunday have more flexible restrictions.
- Friday evening has a later bedtime.
- School holidays temporarily use a different schedule.

### 10.1 Progressive scheduling complexity

Provide three levels of configuration.

#### Simple

Separate configurations for weekdays and weekends.

This should be the default scheduling experience.

#### Custom

Allow individual configurations for each day of the week.

#### Advanced

Allow multiple configurable time periods within each day.

Parents should not need to use advanced scheduling unless they want to.

### 10.2 Weekly schedule editor

Create a visual weekly schedule editor that fits Homy's existing design system.

Display days as columns and time periods or a timeline as rows.

Use colors and labels to distinguish access profiles.

Provide convenient default periods such as:

- Morning
- Afternoon
- Evening
- Night

These must be editable defaults rather than hardcoded restrictions.

Allow parents to:

- Configure custom start and end times.
- Split a day into multiple periods.
- Configure half-days.
- Assign access profiles to periods.
- Copy one day's schedule to another day.
- Apply a schedule to all weekdays.
- Apply a schedule to all weekend days.
- Configure different bedtime hours.
- Configure overnight periods.
- Preview active and upcoming restrictions.

Support drag-and-drop or resizing of schedule periods if it fits the existing UI architecture and remains accessible.

Also provide a simple form-based editing alternative.

### 10.3 Example schedule

A typical school week could look like this:

| Day | Morning | Afternoon | Evening | Night |
|---|---|---|---|---|
| Monday | School | School | Homework / Free time | Bedtime |
| Tuesday | School | School | Homework / Free time | Bedtime |
| Wednesday | School | Free time | Free time | Bedtime |
| Thursday | School | School | Homework / Free time | Bedtime |
| Friday | School | School | Free time | Later bedtime |
| Saturday | Free time | Free time | Family time | Later bedtime |
| Sunday | Free time | Free time | Family time | Bedtime |

This is an illustrative configuration, not a mandatory default.

### 10.4 Daily time allowances

Daily allowances must remain configurable independently of the access schedule.

For example:

| Day | Entertainment allowance |
|---|---|
| Monday | 1 hour |
| Tuesday | 1 hour |
| Wednesday | 2 hours |
| Thursday | 1 hour |
| Friday | 1 hour 30 minutes |
| Saturday | 3 hours |
| Sunday | 3 hours |

Having remaining entertainment time must never automatically authorize an application that is restricted by the active schedule.

For example, a child may have two hours of entertainment available on Wednesday, but entertainment remains inaccessible during school hours.

### 10.5 Temporary schedule exceptions

Allow parents to temporarily replace the regular schedule for:

- School holidays.
- Vacations.
- Birthdays.
- Sick days.
- Special events.
- Custom date ranges.

Support one-time exceptions and automatic restoration of the regular weekly schedule when an exception expires.

Parents should not need to modify their regular weekly configuration for temporary situations.

### 10.6 Calendar integration

Reuse Homy's existing Calendar infrastructure where appropriate.

Optionally allow parents to associate calendar events with access profiles.

For example:

- School events activate School mode.
- Homework events activate Homework mode.
- Family meals activate Family time.
- Holidays activate a more flexible profile.

Calendar integration must remain optional.

Basic scheduling must work independently of calendar events.

### 10.7 Schedule reliability

Account for:

- Time zones.
- Daylight saving time.
- Overnight periods.
- Week boundaries.
- Device restarts.
- Offline operation.
- Configuration synchronization delays.
- Unauthorized device clock changes where detectable.

Avoid ambiguous overlapping periods.

Provide an understandable fallback configuration for periods without an explicitly assigned profile.

---

## 11. Access requests

Children should be able to request exceptions without requiring parents to manually reconfigure their devices.

Support three primary request types:

- Request access to a restricted application.
- Request access to a restricted website.
- Request additional screen time.

Children should optionally be able to include a short explanation.

Parents should receive a notification through Homy's existing notification system.

From Homy, a parent should be able to:

- Approve the request.
- Reject the request.
- Approve temporarily.
- Approve permanently where appropriate.
- Grant a custom duration.

For example:

- Allow an application for 30 minutes.
- Allow a website until the end of the day.
- Permanently add an educational website to the child's allowlist.
- Grant an additional 15 minutes of entertainment.

Requests should have clear statuses:

- Pending.
- Approved.
- Rejected.
- Expired.
- Cancelled.

Temporary approvals must expire automatically.

An approved request must not bypass mandatory safety restrictions or essential security policies.

Notify the child when a request has been resolved.

---

## 12. Safety and geolocation

Physical safety is one of the core features of the sub-application.

Location features should be optional, transparent and independently configurable for each child and device.

### 12.1 Child location

Allow authorized guardians to view the last known location of a child's paired devices.

Display relevant information:

- Child's name.
- Device providing the location.
- Last known position.
- Location accuracy where available.
- Time of the last update.
- Battery level.
- Connectivity status.
- Current safe zone, if applicable.

Use Homy's existing map components if available.

If a child has multiple location-capable devices, allow parents to select a preferred location source.

For example:

- Apple Watch when the child is at school.
- iPhone when the child is travelling.
- Another supported device when the preferred device is unavailable.

Clearly identify which device is reporting the location.

Do not assume that the location of a device always represents the actual location of the child.

Do not present an outdated location as a live position.

### 12.2 Safe zones

Allow parents to define geographical safe zones.

Examples include:

- Home.
- School.
- Grandparents' home.
- Sports club.
- Friend's home.

Safe zones should support:

- Name.
- Address or map location.
- Configurable radius.
- Assigned children.
- Entry notifications.
- Exit notifications.
- Optional active days.
- Optional active hours.

Safe zones may be shared at the household level and assigned individually to children.

For example, multiple children may share the same Home safe zone but attend different schools.

### 12.3 Entry and exit alerts

Parents should be able to receive notifications when a child's authorized device:

- Enters a safe zone.
- Leaves a safe zone.

For example:

- Alex has arrived at school.
- Alex has left school.
- Emma has arrived home.

Allow parents to choose which events generate notifications.

Avoid excessive notifications caused by inaccurate location readings near a safe zone boundary.

Implement appropriate deduplication, accuracy checks and configurable confirmation delays.

Clearly communicate that geofencing alerts may be delayed by operating-system restrictions, connectivity or location accuracy.

### 12.4 Scheduled safe zones

Allow optional time-based expectations.

For example:

- School safe zone active Monday to Friday, 08:00–16:00.
- Home safe zone active during the evening.
- Sports club safe zone active on Wednesday afternoon.

A parent should be able to receive an alert if the device leaves an expected safe zone during its configured active period.

Keep this under advanced safety settings.

Do not make scheduled safe zones mandatory.

### 12.5 Location history

Optionally provide a limited recent location history.

Keep this disabled or minimally configured by default.

Provide configurable retention and deletion options.

Do not collect unnecessarily detailed location histories.

Prioritize current location and safe zone events over continuous movement tracking.

### 12.6 Battery and connectivity alerts

Allow parents to receive optional notifications when:

- A child's device battery is low.
- A location-capable device has been offline for a configurable duration.
- Location information has not been updated recently.
- Required location permissions have been disabled.

Avoid implying that an offline device or missing location automatically indicates danger.

### 12.7 Child check-in

Where appropriate, allow children to manually notify their guardians that they have arrived safely.

For example:

- I'm at school.
- I'm home.
- I'm safe.

Keep this interaction simple and accessible.

### 12.8 Emergency assistance

Consider a simple child-initiated SOS action where supported.

It should notify authorized guardians and provide the latest available location when permitted.

Do not present Homy as a replacement for emergency services or native emergency calling.

Preserve all operating-system emergency functions.

---

## 13. Apple Watch and smartwatch support

Apple Watch support is particularly interesting for parents who want their children to remain reachable without giving them a smartphone.

Investigate whether Homy can support a child wearing a cellular Apple Watch configured through Apple's family-oriented Apple Watch setup.

The intended use cases are:

- Viewing the watch's last known location.
- Receiving safe zone entry and exit notifications.
- Viewing battery status where available.
- Detecting stale location updates.
- Allowing simple child check-ins.
- Providing a simple child-initiated assistance action.
- Displaying relevant parental control information where appropriate.

### 13.1 Technical feasibility

Investigate:

- Independent watchOS applications.
- Apple Watch family setup capabilities.
- Core Location availability on watchOS.
- Background location limitations.
- Geofencing availability.
- Background execution restrictions.
- Cellular connectivity requirements.
- Notification support.
- Device pairing and authentication.
- Battery reporting.
- App Store distribution requirements.
- Regional and carrier availability.

Do not assume that Homy can directly access Apple's Find My location data, Family Sharing location data or native Apple Watch parental control settings.

Only use officially supported APIs and authorized integrations.

### 13.2 Architecture

Determine whether Apple Watch support requires:

- A standalone watchOS application.
- A companion iOS application.
- A combination of watchOS and iOS components.
- A different supported integration.

Validate the architecture on a watch configured for a child without assuming that the child owns an iPhone.

### 13.3 Reliability

Do not claim that continuous real-time tracking or reliable geofencing is available until it has been validated on the actual target watch configuration.

If the required background capabilities are unavailable, explicitly communicate the limitation and offer only supported functionality.

Apple Watch support should be implemented as an optional device capability rather than introducing a separate parental control product.

---

## 14. Parent-facing interface

Integrate Parental Control into Homy's existing sub-application navigation.

Reuse the existing design system.

The interface should primarily be organized around children.

### 14.1 Main overview

Display a list or grid of children with parental controls enabled.

Each child card should show the most relevant information:

- Child's name and avatar.
- Current access profile.
- Remaining entertainment time.
- Next scheduled restriction.
- Protection status.
- Paired device count.
- Pending requests.
- Last known location or safe zone, if enabled.

Provide quick actions such as:

- Pause access.
- Resume access.
- Grant additional time.
- View location.
- Review pending requests.

Avoid displaying every possible setting on the overview.

### 14.2 Child detail

Organize the main child configuration around four tabs or equivalent navigation sections.

#### Access

- Restricted or Filtered access mode.
- Approved applications.
- Restricted applications.
- Approved websites.
- Restricted websites.
- Content protection.
- Always-available applications.

#### Time

- Daily allowance.
- Weekday and weekend allowances.
- Individual day allowances.
- Application-specific limits.
- Remaining time.
- Additional time grants.

#### Schedule

- Current access profile.
- Weekly schedule.
- Weekday and weekend configuration.
- Half-day configuration.
- Bedtime.
- Reusable access profiles.
- Temporary exceptions.

#### Safety

- Last known location.
- Preferred location device.
- Safe zones.
- Entry and exit notifications.
- Battery and connectivity status.
- Optional recent location history.

Provide device management and advanced settings through secondary navigation or contextual actions.

### 14.3 Household-level resources

Provide a simple place to manage shared resources:

- Access presets.
- Schedule templates.
- Shared safe zones.
- Optional household defaults.

Avoid forcing parents to configure household-level resources before configuring their first child.

### 14.4 Device detail

A device detail view should provide:

- Device information.
- Protection status.
- Synchronization status.
- Supported capabilities.
- Missing permissions.
- Inherited child settings.
- Optional device-specific overrides.
- Troubleshooting information.
- Device revocation.

Keep device-specific settings out of the primary child configuration unless needed.

### 14.5 Human-readable summaries

Provide understandable summaries of active restrictions.

For example:

> School mode until 12:00. Free time from 12:00 to 17:00. Two hours of entertainment available today.

Or:

> Alex can access 8 approved applications and 5 approved websites. Bedtime starts at 20:30.

Or:

> Alex's Apple Watch was last located at school 4 minutes ago.

Summaries must reflect actual configuration and confirmed device status.

---

## 15. Child-facing experience

Provide a lightweight child-facing experience.

This may be integrated into the existing Homy application or implemented as a companion application, depending on the selected architecture.

The child should be able to understand:

- Which restrictions are currently active.
- Which applications are available.
- How much screen time remains.
- When the next access period begins.
- When bedtime starts.
- Whether a request has been approved.

Provide simple actions to:

- Request access to an application.
- Request access to a website.
- Request additional time.
- View request status.
- Check in with parents.
- Request assistance where supported.

Where operating-system APIs permit, customize restriction screens to explain why access is unavailable.

For example:

> This application is unavailable during school hours. You can access it again at 12:00.

Or:

> You have used your entertainment time for today. You can ask your parent for more time.

Monitoring and location sharing must be transparent to the child.

Do not expose parental settings or allow unauthorized changes.

---

## 16. Onboarding

Create a short onboarding flow that allows a parent to protect a child's device within a few minutes.

Suggested flow:

### Step 1 — Select a child

Choose an existing Homy household member.

### Step 2 — Pair a device

Display a QR code or pairing code and guide the parent through the device-specific setup process.

### Step 3 — Choose a preset

Offer a small number of understandable starting configurations:

- First device.
- School child.
- Teenager.
- Safety only.
- Custom configuration.

### Step 4 — Approve essential access

Allow the parent to select essential applications, approved entertainment applications and approved websites.

### Step 5 — Configure time and schedule

Offer simple weekday and weekend settings.

Allow this step to be skipped.

### Step 6 — Configure safety

Optionally enable authorized location sharing and create a first safe zone.

Allow this step to be skipped.

### Step 7 — Verify protection

Display which restrictions have been successfully applied and which require additional permissions or configuration.

Do not mark onboarding as fully protected if critical restrictions have not been confirmed by the device.

Allow the parent to complete additional configuration later.

---

## 17. Rule resolution

Implement a centralized, deterministic configuration resolution mechanism.

Keep the rule system internally consistent without exposing unnecessary complexity in the UI.

Resolve the effective configuration using:

1. Mandatory system and emergency access.
2. Non-overridable safety restrictions.
3. Authorized temporary parental overrides.
4. Date-specific schedule exceptions.
5. Active weekly schedule and access profile.
6. Device-specific overrides.
7. Child-specific default configuration.
8. Household defaults.

Apply daily and application-specific time allowances as additional constraints on the resulting configuration.

An available time allowance must never automatically authorize an otherwise restricted application or website.

Device-specific overrides must not bypass mandatory safety restrictions.

Temporary access grants should have explicit scopes and expiration times.

Define predictable behavior for:

- Conflicting rules.
- Overlapping schedules.
- Missing profiles.
- Deleted presets.
- Unsupported device capabilities.
- Offline devices.
- Expired exceptions.
- Concurrent guardian changes.

Provide a rule preview mechanism that allows a parent to understand which restrictions will apply at a given date and time.

Keep this preview optional and accessible through advanced settings.

Use a simple internal model appropriate for the actual requirements. Do not introduce a generic visual programming or automation engine unnecessarily.

---

## 18. Native platform implementation

The backend alone cannot enforce parental controls.

Restrictions must be implemented through supported native operating-system mechanisms.

### 18.1 iOS and iPadOS

Investigate official Apple frameworks, including:

- FamilyControls.
- ManagedSettings.
- ManagedSettingsUI.
- DeviceActivity.
- Core Location.
- UserNotifications.

Investigate:

- Family Controls distribution entitlements.
- Child authorization through Apple Family Sharing.
- Required application extensions.
- Application and website selection.
- Privacy-preserving application tokens.
- Application shielding.
- Website filtering.
- Usage thresholds.
- Scheduled restrictions.
- Offline enforcement.
- Remote configuration limitations.
- Protection against unauthorized removal.
- App Store review requirements.

Determine which capabilities require configuration or approval on the child's device.

Do not assume that all native Apple Screen Time settings can be controlled by third-party applications.

Request or identify required entitlements early in the development process.

### 18.2 Android

Investigate supported Android mechanisms, including:

- UsageStatsManager.
- AccessibilityService, where legitimately permitted.
- VpnService.
- DevicePolicyManager.
- WorkManager.
- Location and geofencing APIs.
- Notification APIs.

Investigate:

- Application usage monitoring.
- Application restriction mechanisms.
- Domain and network filtering.
- Background execution.
- Battery optimization restrictions.
- Device owner and managed-device capabilities.
- Installation and uninstallation restrictions.
- Google Play policies for parental control applications.
- Accessibility and VPN disclosure requirements.
- Child monitoring and location permissions.

Clearly distinguish capabilities available to an ordinary installed application from those requiring special device provisioning.

### 18.3 macOS

Investigate supported mechanisms for:

- Application access restrictions.
- Website and network filtering.
- Network Extensions.
- System Extensions.
- Background services.
- Usage monitoring.
- Standard versus administrator accounts.
- Location services.
- Installation and removal protection.
- Code signing and notarization.
- Required entitlements and permissions.

Do not assume that iOS FamilyControls APIs provide equivalent native macOS capabilities.

### 18.4 Windows

Investigate supported mechanisms for:

- Application access restrictions.
- Application usage monitoring.
- Network filtering.
- Windows Filtering Platform.
- Application control policies.
- Background services.
- Standard versus administrator accounts.
- Location services.
- Installation and removal protection.

Account for Windows edition differences, administrator privileges and deployment requirements.

Do not assume that Homy can directly control Microsoft Family Safety settings.

### 18.5 Native implementation principles

Use only legitimate, supported operating-system capabilities.

Do not:

- Require rooting or jailbreaking.
- Exploit operating-system vulnerabilities.
- Secretly install monitoring software.
- Hide monitoring from the device user.
- Circumvent platform security mechanisms.
- Claim unsupported enforcement capabilities.

Where a feature requires managed-device provisioning, explain this clearly and keep it separate from the ordinary consumer setup experience.

---

## 19. Backend and data models

Adapt the implementation to Homy's existing backend and database architecture.

The following are conceptual entities, not mandatory table or class names.

### 19.1 Core entities

Consider models representing:

- Child parental control configuration.
- Paired device.
- Device capabilities.
- Device-specific configuration overrides.
- Access profile.
- Application access rule.
- Website access rule.
- Content protection configuration.
- Daily time allowance.
- Application time allowance.
- Weekly schedule.
- Schedule period.
- Schedule exception.
- Access request.
- Temporary access grant.
- Device protection status.
- Configuration revision.
- Device configuration acknowledgement.
- Safe zone.
- Child safe zone assignment.
- Authorized location update.
- Safe zone event.
- Notification preferences.
- Parental configuration audit event.

Reuse existing household, member, user, calendar and notification models.

Avoid duplicating data already managed by Homy.

### 19.2 Configuration ownership

Ensure that:

- Shared resources belong to a household.
- Child configurations belong to existing household members.
- Devices belong to a specific child.
- Device overrides are explicitly scoped.
- Requests belong to a child and, where relevant, a device.
- Location records are associated with an authorized reporting device.
- Safe zones can be shared and assigned to multiple children.

Enforce household isolation and ownership on the backend.

### 19.3 Configuration versioning

Maintain versioned parental control configurations.

Devices should be able to report:

- Last received configuration revision.
- Last successfully applied revision.
- Applied capabilities.
- Failed or unsupported restrictions.
- Current protection state.
- Last synchronization time.

Do not treat a successful database update as proof that restrictions have been applied to a device.

### 19.4 APIs

Follow Homy's existing API conventions.

Provide appropriate operations for:

- Managing child configurations.
- Pairing and revoking devices.
- Managing access profiles.
- Managing application and website rules.
- Managing time allowances.
- Managing schedules and exceptions.
- Submitting and resolving requests.
- Synchronizing device configurations.
- Acknowledging applied configurations.
- Reporting device capabilities and protection status.
- Managing safe zones.
- Receiving authorized location updates.
- Receiving safe zone events.
- Managing notification preferences.

Do not introduce a new API framework unless genuinely necessary.

---

## 20. Synchronization and offline enforcement

The backend should be the authoritative source of the desired parental control configuration.

Paired devices should synchronize the configuration and enforce supported restrictions locally.

### 20.1 Synchronization

Reuse Homy's existing real-time communication, push notification or synchronization infrastructure where possible.

Support:

- Initial configuration synchronization.
- Configuration updates.
- Device acknowledgements.
- Retry mechanisms.
- Idempotent updates.
- Configuration versioning.
- Reconnection after offline periods.
- Conflict handling.

Push notifications may trigger synchronization but must not be treated as a guarantee of immediate delivery or execution.

### 20.2 Offline behavior

Devices should continue enforcing the last successfully applied configuration when offline, wherever supported.

Weekly schedules and time limits should not require a permanent connection to the Homy backend.

Temporary grants should expire locally when technically possible.

An offline device must not automatically become unrestricted.

### 20.3 Parent visibility

Clearly distinguish between:

- Configuration saved.
- Configuration sent.
- Configuration received.
- Configuration applied.
- Configuration partially applied.
- Configuration failed.

Show pending changes without misleading parents into believing they are already enforced.

---

## 21. Notifications

Reuse Homy's existing notification infrastructure.

Support notifications for:

- New access requests.
- Approved or rejected requests.
- Additional time grants.
- Upcoming restrictions.
- Time allowances reached.
- Safe zone entry.
- Safe zone exit.
- Low battery.
- Device offline.
- Stale location information.
- Protection disabled.
- Required permissions revoked.
- Important configuration synchronization failures.

Allow parents to configure notification preferences per child.

Avoid excessive notifications.

Deduplicate repeated events and provide sensible cooldown periods.

Use clear, non-alarming language unless an event genuinely requires immediate attention.

---

## 22. Security and privacy

Parental control and child location information are sensitive.

Security and privacy must be fundamental implementation requirements.

### 22.1 Authorization

Reuse Homy's existing authentication and household permission system.

Ensure that:

- Only authorized guardians can modify restrictions.
- Only authorized guardians can view child location information.
- Children cannot modify their own restrictions without approval.
- Household data cannot be accessed across household boundaries.
- Device credentials cannot be reused to impersonate another device.

Consider parental PIN or biometric confirmation for sensitive actions where appropriate.

### 22.2 Device security

Use:

- Secure device pairing.
- Temporary pairing credentials.
- Authenticated device communication.
- Encrypted network communication.
- Secure local credential storage.
- Device credential revocation.
- Appropriate rate limiting.
- Input validation.
- Protection against replayed or duplicated requests.

Do not store credentials insecurely.

### 22.3 Tamper protection

Use legitimate operating-system mechanisms to protect restrictions against unauthorized removal or modification where supported.

Detect and report:

- Disabled permissions.
- Removed or disabled native services.
- Disabled filtering.
- Revoked location authorization.
- Configuration synchronization failures.

Do not promise that a consumer application cannot be uninstalled unless the actual platform configuration provides that guarantee.

### 22.4 Privacy

Collect only information necessary for the selected features.

Prefer:

- Aggregate usage statistics.
- Current protection status.
- Last known location.
- Safe zone events.
- Limited optional location history.

Provide:

- Transparent monitoring information.
- Configurable retention.
- Data deletion.
- Device revocation.
- Clear authorization and consent flows.
- Appropriate audit records.

Consider applicable child privacy and data protection requirements, including Swiss data protection law and GDPR where relevant.

Do not implement:

- Keylogging.
- Screenshot monitoring.
- Private message inspection.
- Microphone recording.
- Remote camera access.
- Covert location tracking.
- Full browsing history surveillance.
- Unrelated social media monitoring.

---

## 23. Testing

Follow Homy's existing testing conventions.

Add appropriate automated tests for:

- Household isolation.
- Guardian authorization.
- Device pairing.
- Device revocation.
- Child configuration inheritance.
- Device-specific overrides.
- Preset application.
- Access allowlist resolution.
- Website rule resolution.
- Time allowance calculation.
- Weekday and weekend differences.
- Individual day configurations.
- Half-day schedules.
- Overnight schedules.
- Daylight saving time.
- Schedule exceptions.
- Temporary grant expiration.
- Access request workflows.
- Configuration versioning.
- Device acknowledgements.
- Offline synchronization.
- Safe zone entry and exit events.
- Location accuracy handling.
- Notification deduplication.
- Data retention and deletion.

### 23.1 Real-device testing

Native enforcement must be validated on actual supported devices.

Test scenarios including:

- Opening an approved application.
- Opening an unapproved application.
- Accessing an approved website.
- Accessing an unapproved website.
- Using alternative supported browsers.
- Installing a new application.
- Reaching a time limit.
- Transitioning between scheduled profiles.
- Entering bedtime.
- Receiving a temporary grant.
- Expiration of a temporary grant.
- Restarting a device.
- Losing internet connectivity.
- Restoring internet connectivity.
- Disabling required permissions.
- Removing the companion application where possible.
- Entering and leaving a safe zone.
- Receiving location alerts.
- Reporting stale location information.

Validate emergency and essential communication access.

Do not consider simulated UI behavior sufficient proof of native enforcement.

---

## 24. Implementation phases

Implement the sub-application incrementally.

### Phase 1 — Repository analysis and technical feasibility

- Inspect the existing Homy repository.
- Identify reusable infrastructure.
- Establish the native platform capability matrix.
- Identify required permissions and entitlements.
- Select the initial device architecture.
- Validate the most critical application and website allowlisting capabilities.
- Identify platform-specific blockers.

### Phase 2 — Core sub-application

- Add Parental Control to Homy's navigation.
- Reuse existing household members.
- Implement child-centric configuration.
- Implement device pairing.
- Implement device management.
- Implement protection status.
- Implement the basic parent-facing interface.

### Phase 3 — Access restrictions

- Implement Restricted and Filtered access modes.
- Implement application allowlists and blacklists.
- Implement website allowlists and blacklists.
- Implement essential application exceptions.
- Implement basic content protection.
- Implement native enforcement on the initial supported platform.
- Implement remote configuration and acknowledgements.

This is the most important functional phase.

Validate that children cannot access unapproved applications and websites through supported enforcement paths.

### Phase 4 — Time and scheduling

- Implement daily allowances.
- Implement weekday and weekend differences.
- Implement individual day allowances.
- Implement application-specific limits.
- Implement reusable access profiles.
- Implement the weekly schedule editor.
- Implement half-day and custom time periods.
- Implement bedtime.
- Implement temporary schedule exceptions.
- Implement remote pause.

### Phase 5 — Requests and child experience

- Implement access requests.
- Implement temporary approvals.
- Implement additional time grants.
- Implement child-facing status and schedule information.
- Implement relevant notifications.

### Phase 6 — Safety

- Implement authorized device location.
- Implement safe zones.
- Implement entry and exit alerts.
- Implement optional scheduled safe zones.
- Implement battery and connectivity alerts.
- Implement optional recent location history.
- Implement child check-ins.

### Phase 7 — Smartwatch support

- Validate Apple Watch family setup compatibility.
- Investigate independent watchOS application requirements.
- Validate authorized location reporting.
- Validate background execution and geofencing feasibility.
- Implement supported smartwatch capabilities.
- Clearly document limitations.

### Phase 8 — Additional platforms and production readiness

- Extend native enforcement to additional supported platforms.
- Complete security testing.
- Complete real-device testing.
- Validate offline behavior.
- Validate distribution requirements.
- Improve protection diagnostics.
- Complete documentation.

Do not delay a working implementation on one platform while attempting to achieve feature parity across every platform.

---

## 25. Acceptance criteria

The implementation should satisfy the following practical scenarios.

### Scenario A — First device

A parent can select an existing child, pair a device, choose a restrictive preset and approve a small number of applications and websites.

The child cannot access unapproved applications or websites through supported enforcement paths.

The parent can verify that the restrictions have actually been applied.

### Scenario B — Multiple children

A parent can configure two children with completely different access permissions, time allowances and weekly schedules.

Changes to one child's configuration do not unintentionally affect the other child.

### Scenario C — Multiple devices

A child can have an iPhone, iPad and smartwatch.

The devices inherit the child's configuration.

The parent can optionally configure different access restrictions for the iPad without changing the iPhone configuration.

Unsupported restrictions are clearly identified.

### Scenario D — School week

A parent can configure:

- School restrictions on weekdays.
- Free time on Wednesday afternoon.
- Different weekend allowances.
- Later bedtime on Friday and Saturday.

The correct profiles automatically activate at the configured times.

### Scenario E — Temporary exception

A parent can activate a holiday schedule for a specific date range.

The regular weekly schedule automatically resumes when the exception expires.

### Scenario F — Access request

A child requests access to a restricted application.

A parent receives the request in Homy and grants access for 30 minutes.

The temporary permission expires automatically.

### Scenario G — Screen time

A child has one hour of entertainment time on Monday and three hours on Saturday.

Essential applications remain available after the entertainment allowance is exhausted.

Scheduled restrictions still apply even when entertainment time remains.

### Scenario H — Safe zones

A parent creates Home and School safe zones and assigns them to a child.

The parent receives supported arrival and departure notifications.

Location accuracy and update timestamps are visible.

### Scenario I — Apple Watch

Where supported and validated, a child can wear an authorized cellular Apple Watch without owning a smartphone.

The parent can view the watch's available location information through Homy and receive supported safety alerts.

Unsupported capabilities are clearly communicated.

### Scenario J — Offline protection

A child's device loses internet connectivity.

The last successfully applied restrictions remain active wherever the platform supports offline enforcement.

The parent can see that the device is offline and when protection was last confirmed.

### Scenario K — Disabled protection

A required device permission is revoked.

The device reports the change when possible.

Homy displays an accurate protection warning and explains how to restore protection.

---

## 26. Implementation instructions

Before writing significant amounts of code:

1. Inspect the repository.
2. Identify existing reusable infrastructure.
3. Establish a platform capability matrix.
4. Propose the simplest suitable architecture.
5. Identify required entitlements and external prerequisites.
6. Identify technical blockers and important assumptions.
7. Define an incremental implementation plan.

Then proceed with implementation using the existing project conventions.

During implementation:

- Keep the architecture as simple as possible.
- Reuse existing components and services.
- Avoid unnecessary dependencies.
- Avoid introducing a generic rules engine unless genuinely required.
- Keep platform-specific enforcement isolated behind appropriate interfaces.
- Implement necessary database migrations.
- Add appropriate automated tests.
- Run relevant tests and build checks.
- Document native behavior and limitations.
- Maintain an implementation checklist.
- Avoid breaking unrelated Homy functionality.

If a significant decision cannot safely be made from the repository or official platform documentation, ask for clarification.

Do not invent repository details, fake integrations, fake operating-system capabilities or production-ready enforcement guarantees.

Do not mark unfinished native functionality as operational.

If an entitlement, permission, external service or physical device is required, explicitly identify the prerequisite.

Do not expand the product into unrelated parental control or surveillance functionality.

The final result should be a cohesive, extensible and production-oriented Parental Control sub-application that makes household digital safety simple.

The highest priorities are:

1. Reliable application and website allowlisting.
2. Child-centric configuration shared across devices.
3. Simple weekday, weekend and half-day scheduling.
4. Optional screen time limitations.
5. Authorized geolocation and safe zone alerts.
6. Clear confirmation that protections are actually active.

Above all, parents should be able to configure a child's device within a few minutes and confidently understand what their child can access, when they can access it and whether the configured protections are working.
