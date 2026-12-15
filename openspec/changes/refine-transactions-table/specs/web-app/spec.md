## MODIFIED Requirements

### Requirement: Computer and phone
Every page SHALL work from 360 pixels wide, and the page as a whole MUST NOT scroll sideways. On a screen at least 1024 pixels wide, a form for one item of a list SHALL open beside the list. On a screen wide enough for both, the list SHALL keep its width and place when the form opens or closes. On a narrower screen the form SHALL take the place of the list.

#### Scenario: Form on a computer
- **WHEN** a user opens a transaction on a screen 1440 pixels wide
- **THEN** the form is to the right of the list, and the list keeps its width, its place and its filter

#### Scenario: Form on a phone
- **WHEN** a user opens a transaction on a phone and then goes back
- **THEN** the form was shown alone, and the list appears again with the same filter

#### Scenario: Text field on a phone
- **WHEN** a user taps a text field on an iPhone
- **THEN** the page does not zoom in
