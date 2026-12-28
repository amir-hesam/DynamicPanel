import 'package:flutter_test/flutter_test.dart';
import 'package:dynamicpanel_app/main.dart';

void main() {
  testWidgets('DynamicPanelApp renders login screen', (WidgetTester tester) async {
    await tester.pumpWidget(const DynamicPanelApp());
    expect(find.text('DynamicPanel'), findsOneWidget);
  });
}
