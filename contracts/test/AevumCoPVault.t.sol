// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.28;

import "../src/AevumCoPVault.sol";

/// @notice Lightweight mock tUSD8 ERC-20 for local Foundry unit & fuzz tests.
contract MockTUsd8 is IERC20 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;

    function mint(address to, uint256 value) external {
        balanceOf[to] += value;
    }

    function approve(address spender, uint256 value) external returns (bool) {
        allowance[msg.sender][spender] = value;
        return true;
    }

    function transfer(address to, uint256 value) external returns (bool) {
        require(balanceOf[msg.sender] >= value, "insufficient");
        balanceOf[msg.sender] -= value;
        balanceOf[to] += value;
        return true;
    }

    function transferFrom(address from, address to, uint256 value) external returns (bool) {
        require(balanceOf[from] >= value, "insufficient");
        require(allowance[from][msg.sender] >= value, "allowance");
        allowance[from][msg.sender] -= value;
        balanceOf[from] -= value;
        balanceOf[to] += value;
        return true;
    }
}

interface Vm {
    function prank(address msgSender) external;
    function warp(uint256 newTimestamp) external;
    function expectRevert(bytes4 selector) external;
}

contract AevumCoPVaultTest {
    Vm private constant VM = Vm(address(uint160(uint256(keccak256("hevm cheat code")))));

    MockTUsd8 private token;
    AevumCoPVault private vault;

    address private constant EMPLOYER = address(0x1111);
    address private constant ALICE = address(0x2222);
    address private constant SPOOF = address(0x3333);

    bytes32 private constant ALICE_COMMIT = keccak256("alice treasury ltd:qday-2026");

    function setUp() public {
        token = new MockTUsd8();
        vault = new AevumCoPVault(address(token));
        token.mint(EMPLOYER, 100_000_000);
        VM.prank(ALICE);
        vault.registerPayee(ALICE_COMMIT, keccak256("alice"));
    }

    function testGuardedPaymentRevertsOnPoisonedPayee() public {
        VM.prank(EMPLOYER);
        token.approve(address(vault), 1_000_000);
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.PayeeNotVerified.selector);
        vault.createGuardedPayment(SPOOF, 1_000_000, ALICE_COMMIT, uint64(block.timestamp + 3600));
    }

    function testGuardedPaymentClaimEndToEnd() public {
        VM.prank(EMPLOYER);
        token.approve(address(vault), 1_000_000);
        VM.prank(EMPLOYER);
        uint256 id = vault.createGuardedPayment(ALICE, 1_000_000, ALICE_COMMIT, uint64(block.timestamp + 3600));
        VM.prank(ALICE);
        vault.confirmAndClaim(id);
        require(token.balanceOf(ALICE) == 1_000_000, "alice balance mismatch");
    }

    function testVestingStreamConservationOnRevoke() public {
        VM.warp(1_000);
        VM.prank(EMPLOYER);
        token.approve(address(vault), 10_000_000);
        VM.prank(EMPLOYER);
        uint256 sid = vault.createStream(ALICE, 10_000_000, ALICE_COMMIT, 1_000, 1_250, 2_000);

        VM.warp(1_500);
        VM.prank(EMPLOYER);
        vault.revokeStream(sid);

        require(token.balanceOf(ALICE) == 5_000_000, "alice vested mismatch");
        require(token.balanceOf(EMPLOYER) == 95_000_000, "employer refund mismatch");
    }
}
