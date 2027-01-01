Feature: Member Account, Billing, and Club Directory
  As a club applicant, member, or administrator
  I want to submit applications, sign in, manage my profile, renew membership, and administer members
  So that every account workflow works reliably in the browser

  Scenario: Public load error retry, auth query messages, and bfcache pageshow restore
    Given the account URL is "https://gantclub.ee/account/?auth=failed"
    And the member API returns a guest Google and Fienta session
    When I mount the Account page
    Then the account error alert shows "Вход не удался"
    When the account URL is "https://gantclub.ee/account/"
    And the member API session initially fails with status 500
    When I mount a fresh Account page
    Then the account error alert shows "Сервис временно недоступен"
    When the member API recovers with a guest Google and Fienta session
    And I click the retry load button
    Then the Google quick-auth button is visible
    When a cached pageshow event fires with persisted "false" then "true"
    Then location reload was invoked once

  Scenario: Submitting an application with busy lock, copying secret code, and opening checkout
    Given the account URL is "https://gantclub.ee/account/?auth=cancel"
    And the member API returns a guest Google and Fienta session
    When I mount the Account page
    Then the status feedback shows "Вход отменён"
    When I test unsaved checkout confirmation and Google quick auth on the form
    And I fill in the public application fields and trigger duplicate submit while busy
    And I submit the application while Fienta billing is enabled
    Then the sent confirmation displays the new access code
    When I copy the access code to clipboard
    Then clipboard received the secret access code
    When I open checkout from the sent view
    Then confirm prompt was shown and checkout location assign was called

  Scenario: Sent view without Fienta billing and access code login flow
    Given the member API returns a guest session with Fienta disabled
    When I mount the Account page
    Then the account page mentions "Оплата через Fienta пока недоступна."
    When I fill in the public application fields and submit
    Then the sent confirmation has a single gold open-account button
    When I submit the open-account form on the sent view
    Then the account reloads session without errors

  Scenario: Email login OTP, retrying another code, and toggling personal access code login
    Given the member API returns a guest session with email OTP and providers
    When I mount the Account page
    And I switch to the login view
    And I click the access code mode toggle twice
    And I submit login email to start email verification
    Then the email code verification step is shown
    When I click request another code
    Then the login email form is restored cleanly
    When I enter login email "member@example.org" and click Google OAuth button
    Then location assign received the Google OAuth URL
    When I submit email verification and enter a valid 6-digit code
    Then the signed-in provisional member profile is displayed

  Scenario: Pending OAuth linking without email enabled shows fallback notice
    Given the member API returns a pending Google link session with email disabled
    When I mount the Account page
    Then the pending provider notice mentions "Подтверждение почты пока недоступно"
    And clicking back returns to the application form

  Scenario: Provisional member confirms address, saves profile, refreshes payment, and handles expired/active subscriptions
    Given the member API returns a signed-in provisional member with active non-renewable subscription
    When I mount the Account page
    Then the membership panel notes renewal opens 7 days before expiry
    When I click confirm email address button
    Then confirm email feedback is shown
    When the member API returns a verified member with active renewable subscription
    And I click retry load or reload session after profile edit
    And I edit the occupation field and submit profile save
    Then saved profile feedback is displayed
    When I refresh Fienta payment twice with and without message
    Then payment feedback is shown on refresh with message
    When I click checkout on signed-in profile view
    Then checkout receives the member session request
    When the member API updates session to expired subscription and billing error
    And I logout while dirty and then confirming logout
    Then location replace navigates away cleanly

  Scenario: Administrator manages member directory tabs, pagination, safe/unsafe links, roles, and errors
    Given the member API returns an admin account with multi-page directory containing safe and unsafe links
    When I mount the Account page
    Then the admin badge and cabinet tabs are visible
    When I switch to the club directory tab
    Then the directory renders 4 member rows including empty name fallback and billing error notice
    When I verify social link filtering for safe and unsafe URLs
    Then safe HTTPS URL renders as a link while javascript URL is omitted
    When I advance to page 2 and back to page 1 and force refresh directory
    Then page 2 shows no-entries message and page 1 restores members
    When I promote a member to admin and demote an admin back to member
    Then role update feedback confirms both promotion and demotion
    When the member API returns an empty member directory error
    And I click refresh directory
    Then the account error alert shows the directory error
    When I switch back to the profile tab and role change happens safely
    Then the profile form is visible again
    When I reopen the club directory tab after returning to the profile tab
    Then the account error alert shows the directory error
    When I mount a fresh admin account whose initial directory load fails and click refresh
    Then the account error alert shows the directory error

  Scenario: Signed-out error feedback on missing session and logout error path
    Given the member API returns an admin account whose logout fails
    When I mount the Account page
    And I attempt logout and receive an API error
    Then the account error alert shows the API error message

  Scenario: Signed-in member connects personal calendar subscription feeds
    Given the member API returns a verified member with active renewable subscription
    When I mount the Account page
    And I switch to the personal calendar tab
    Then the personal calendar tab displays Google, Apple, Outlook, and ICS links
    When I copy the calendar subscription URL
    Then clipboard received the calendar subscription URL and status feedback is shown

  Scenario: Account controller restores code step, provisional profile, duplicate application, and unsaved email guard
    When I exercise account controller edge cases for code restore, duplicate apply, and unsaved profile edits
    Then every account controller guard returns the expected state and message
